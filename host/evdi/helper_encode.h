/*
 * helper_encode.h: optional in-process H.264 encoding (USCREEN_HELPER_ENCODE=1).
 *
 * Part of evdi_helper.c: this file is #included by it exactly once, in the order listed there, so the
 * whole helper is still one translation unit. It is not a header and cannot be compiled on its own.
 *
 * Why (experiments_and_findings/107, round 4): with the default path every frame crosses into the
 * GPU twice over. The helper writes 6 MB of NV12 into the capture FIFO, and ffmpeg's hwupload then
 * copies it into a tiled VA surface on the CPU, about 10 ms a frame at 2560x1600. That copy caps the
 * whole pipeline near 60 fps, so a faster keepalive only queues frames and adds lag. Here the helper's
 * own NV12 buffers are the VA surfaces (VA_SURFACE_ATTRIB_MEM_TYPE_USER_PTR): the converter writes
 * straight into memory the encoder reads, and nothing is copied. Measured with the same encoder
 * settings: 15.5 ms per frame with the copy, 5.5 ms without, bit-identical output.
 *
 * Output: the encoded packets go into the capture FIFO as AVI "00dc" chunks after a short header
 * ending in "movi", the same framing ffmpeg's AVI muxer produced, so the daemon's AVI demuxer reads
 * them unchanged. The daemon runs `cat FIFO` in place of ffmpeg (see host/src/capture/spawn.rs).
 *
 * If a user-pointer surface cannot be made (an odd stream size, another driver), each frame is copied
 * into a pooled surface instead: still one copy fewer than the FIFO path.
 *
 * Sizes (record 110, measured 17 Dec 2026 with zcbench on the Intel iHD driver): the driver accepts a
 * user-pointer surface of any size, but encoding from it fails ("Encode failed: -5") unless the width
 * is a multiple of 64 and the height a multiple of 16. 2560x1600 works; 2340x1080 (Galaxy A55),
 * 1920x1080 and 2560x1080 fail. Those sizes take the copy path. If an encode from a user-pointer
 * surface still fails on some other driver, the encoder reopens on the copy path instead of the helper
 * giving up, which the daemon saw as a crash and restarted every 40 s.
 *
 * Threads: the writer thread opens and uses the encoder. The event thread tears it down on a mode
 * change, before it frees the buffers the surfaces point into. g_enc_mutex serialises the two.
 */
/* Builds without libavcodec/libva (the portable release tarball) define USCREEN_NO_HELPER_ENCODE:
   the helper then always sends raw NV12 and ffmpeg encodes, as before round 4. */
#ifndef USCREEN_NO_HELPER_ENCODE
/* Read by the daemon (capture/helper.rs, helper_encodes) to know this helper can encode, so
   helper encoding can be the default without running the helper first. */
__attribute__((used)) static const char uscreen_caps_marker[] = "USCREEN_CAPS=helper-encode-v1";
// PLATFORM(linux): libva + libavcodec (h264_vaapi)
#include <libavcodec/avcodec.h>
#include <libavutil/hwcontext.h>
#include <libavutil/hwcontext_vaapi.h>
#include <libavutil/log.h>
#include <libavutil/opt.h>
#include <va/va.h>

/* Set from USCREEN_HELPER_ENCODE=1: encode here and write AVI chunks to the FIFO. */
static int g_enc_enabled = 0;
/* Constant quantiser (USCREEN_HELPER_QP, default 24 like the daemon's quality). */
static int g_enc_qp = 24;
/* Serialises encoder use (writer thread) against teardown (event thread). */
static pthread_mutex_t g_enc_mutex = PTHREAD_MUTEX_INITIALIZER;
static AVBufferRef *g_enc_dev = NULL;
static AVBufferRef *g_enc_frames = NULL;
static AVCodecContext *g_enc = NULL;
static AVPacket *g_enc_pkt = NULL;
/* The helper's three NV12 buffers and the user-pointer surfaces over them. */
#define ENC_SURFACES 3
static unsigned char *g_enc_mem[ENC_SURFACES];
static VASurfaceID g_enc_surf[ENC_SURFACES];
static int g_enc_nsurf = 0;
/* 1 when the buffers are wrapped as surfaces (no copy), 0 when each frame is copied in. */
static int g_enc_zero_copy = 0;
/* Make the next frame an IDR (a new reader of the FIFO needs SPS, PPS and a keyframe). */
static volatile int g_enc_force_idr = 1;
/* Set by the event thread when it could not tear down (writer stuck): the writer does it. */
static volatile int g_enc_reset_pending = 0;
/* Set after the encoder failed to open, so the log is not flooded every frame. */
static int g_enc_open_failed = 0;
/* Set after an encode from a user-pointer surface failed: use the copy path from then on. */
static int g_enc_zc_broken = 0;
static int64_t g_enc_pts = 0;
/* Statistics for the 5 s line: frames encoded, total encode time, bytes, copied frames. */
static long long g_enc_n = 0, g_enc_sum_us = 0, g_enc_bytes = 0, g_enc_copied_n = 0;

/* Free callback for AVFrame buffers that only carry a surface id. */
static void enc_noop_free(void *opaque, uint8_t *data) {
  (void)opaque;
  (void)data;
}

static VADisplay enc_display(void) {
  AVHWDeviceContext *d = (AVHWDeviceContext *)g_enc_dev->data;
  return ((AVVAAPIDeviceContext *)d->hwctx)->display;
}

/* Tear everything down. Caller holds g_enc_mutex. */
static void enc_destroy_locked(void) {
  if (g_enc)
    avcodec_free_context(&g_enc);
  if (g_enc_pkt)
    av_packet_free(&g_enc_pkt);
  if (g_enc_dev && g_enc_nsurf > 0)
    vaDestroySurfaces(enc_display(), g_enc_surf, g_enc_nsurf);
  g_enc_nsurf = 0;
  g_enc_zero_copy = 0;
  for (int i = 0; i < ENC_SURFACES; i++)
    g_enc_mem[i] = NULL;
  av_buffer_unref(&g_enc_frames);
  av_buffer_unref(&g_enc_dev);
  g_enc_force_idr = 1;
}

/* Tear down from the event thread before the buffers are freed. */
static void enc_destroy(void) {
  pthread_mutex_lock(&g_enc_mutex);
  enc_destroy_locked();
  g_enc_open_failed = 0; /* a new mode deserves a new attempt */
  pthread_mutex_unlock(&g_enc_mutex);
}

/* Wrap one NV12 buffer (packed, pitch = width) as a VA surface. */
static int enc_wrap_buffer(unsigned char *mem, int w, int h, VASurfaceID *out) {
  size_t ysize = (size_t)w * (size_t)h;
  size_t total = (ysize * 3 / 2 + 4095) & ~(size_t)4095;
  uintptr_t ptr = (uintptr_t)mem;
  VASurfaceAttribExternalBuffers ext;
  memset(&ext, 0, sizeof(ext));
  ext.pixel_format = VA_FOURCC_NV12;
  ext.width = (uint32_t)w;
  ext.height = (uint32_t)h;
  ext.data_size = (uint32_t)total;
  ext.num_planes = 2;
  ext.pitches[0] = (uint32_t)w;
  ext.pitches[1] = (uint32_t)w;
  ext.offsets[0] = 0;
  ext.offsets[1] = (uint32_t)ysize;
  ext.buffers = &ptr;
  ext.num_buffers = 1;
  VASurfaceAttrib at[3];
  memset(at, 0, sizeof(at));
  at[0].type = VASurfaceAttribMemoryType;
  at[0].flags = VA_SURFACE_ATTRIB_SETTABLE;
  at[0].value.type = VAGenericValueTypeInteger;
  at[0].value.value.i = VA_SURFACE_ATTRIB_MEM_TYPE_USER_PTR;
  at[1].type = VASurfaceAttribExternalBufferDescriptor;
  at[1].flags = VA_SURFACE_ATTRIB_SETTABLE;
  at[1].value.type = VAGenericValueTypePointer;
  at[1].value.value.p = &ext;
  at[2].type = VASurfaceAttribPixelFormat;
  at[2].flags = VA_SURFACE_ATTRIB_SETTABLE;
  at[2].value.type = VAGenericValueTypeInteger;
  at[2].value.value.i = VA_FOURCC_NV12;
  VAStatus st = vaCreateSurfaces(enc_display(), VA_RT_FORMAT_YUV420, (unsigned)w, (unsigned)h, out, 1, at, 3);
  if (st != VA_STATUS_SUCCESS) {
    fprintf(stderr, "[evdi-helper] encode: user-pointer surface refused (%s)\n", vaErrorStr(st));
    return -1;
  }
  return 0;
}

/* Open the encoder for w x h and wrap the three buffers. Caller holds g_enc_mutex. */
static int enc_open_locked(int w, int h, unsigned char *bufs[ENC_SURFACES]) {
  av_log_set_level(AV_LOG_WARNING);
  const char *dev = getenv("USCREEN_VAAPI_DEVICE");
  if (!dev || !dev[0])
    dev = "/dev/dri/renderD128";
  if (av_hwdevice_ctx_create(&g_enc_dev, AV_HWDEVICE_TYPE_VAAPI, dev, NULL, 0) < 0) {
    fprintf(stderr, "[evdi-helper] encode: cannot open VAAPI device %s\n", dev);
    return -1;
  }
  g_enc_frames = av_hwframe_ctx_alloc(g_enc_dev);
  AVHWFramesContext *fc = (AVHWFramesContext *)g_enc_frames->data;
  fc->format = AV_PIX_FMT_VAAPI;
  fc->sw_format = AV_PIX_FMT_NV12;
  fc->width = w;
  fc->height = h;
  fc->initial_pool_size = 4;
  if (av_hwframe_ctx_init(g_enc_frames) < 0) {
    fprintf(stderr, "[evdi-helper] encode: frames context failed\n");
    return -1;
  }

  const AVCodec *codec = avcodec_find_encoder_by_name("h264_vaapi");
  if (!codec) {
    fprintf(stderr, "[evdi-helper] encode: h264_vaapi not in this libavcodec\n");
    return -1;
  }
  g_enc = avcodec_alloc_context3(codec);
  int fps = g_fps > 0 ? g_fps : 60;
  g_enc->width = w;
  g_enc->height = h;
  g_enc->time_base = (AVRational){1, fps};
  g_enc->framerate = (AVRational){fps, 1};
  g_enc->pix_fmt = AV_PIX_FMT_VAAPI;
  g_enc->gop_size = fps; /* a keyframe a second, as on the ffmpeg path */
  g_enc->max_b_frames = 0;
  g_enc->flags |= AV_CODEC_FLAG_LOW_DELAY;
  /* BT.709 limited range, what the converter writes and what the CLI path tags. */
  g_enc->color_primaries = AVCOL_PRI_BT709;
  g_enc->color_trc = AVCOL_TRC_BT709;
  g_enc->colorspace = AVCOL_SPC_BT709;
  g_enc->color_range = AVCOL_RANGE_MPEG;
  g_enc->hw_frames_ctx = av_buffer_ref(g_enc_frames);
  av_opt_set(g_enc->priv_data, "rc_mode", "CQP", 0);
  av_opt_set_int(g_enc->priv_data, "qp", g_enc_qp, 0);
  /* 1: each packet comes back before the next frame goes in (no frame held). */
  av_opt_set_int(g_enc->priv_data, "async_depth", 1, 0);
  av_opt_set_int(g_enc->priv_data, "idr_interval", 1, 0);
  if (avcodec_open2(g_enc, codec, NULL) < 0) {
    fprintf(stderr, "[evdi-helper] encode: h264_vaapi failed to open\n");
    return -1;
  }
  g_enc_pkt = av_packet_alloc();

  /* User-pointer surfaces only at sizes the driver encodes from (see the header comment). */
  g_enc_zero_copy = (w % 64 == 0 && h % 16 == 0 && !g_enc_zc_broken) ? 1 : 0;
  for (int i = 0; g_enc_zero_copy && i < ENC_SURFACES; i++) {
    g_enc_mem[i] = bufs[i];
    if (!bufs[i] || ((uintptr_t)bufs[i] & 4095) ||
        enc_wrap_buffer(bufs[i], w, h, &g_enc_surf[g_enc_nsurf]) < 0) {
      g_enc_zero_copy = 0;
      break;
    }
    g_enc_nsurf++;
  }
  if (!g_enc_zero_copy && g_enc_nsurf > 0) {
    vaDestroySurfaces(enc_display(), g_enc_surf, g_enc_nsurf);
    g_enc_nsurf = 0;
  }
  g_enc_pts = 0;
  g_enc_force_idr = 1;
  fprintf(stderr, "[evdi-helper] encode: h264_vaapi %dx%d qp %d at %d fps, %s\n", w, h, g_enc_qp, fps,
          g_enc_zero_copy ? "zero-copy (buffers are the VA surfaces)"
          : (w % 64 || h % 16) ? "one copy per frame (size not a multiple of 64x16)"
          : "one copy per frame (user-pointer surfaces refused)");
  return 0;
}

/*
 * Encode the NV12 frame in buf and hand each packet to emit(data, size), which returns 0 or -1.
 * bufs are the helper's three buffers (to open on first use). Returns 0, or -1 when the encoder is
 * unavailable or emit failed. Called from the writer thread only.
 */
static int enc_encode(unsigned char *buf, int w, int h, unsigned char *bufs[ENC_SURFACES],
                      int (*emit)(const uint8_t *, int)) {
  int ret = 0;
  pthread_mutex_lock(&g_enc_mutex);
  if (g_enc_reset_pending) {
    enc_destroy_locked();
    g_enc_reset_pending = 0;
  }
  if (!g_enc) {
    if (g_enc_open_failed) {
      pthread_mutex_unlock(&g_enc_mutex);
      return -1;
    }
    if (enc_open_locked(w, h, bufs) < 0) {
      enc_destroy_locked();
      g_enc_open_failed = 1;
      pthread_mutex_unlock(&g_enc_mutex);
      return -1;
    }
  }

  long long t0 = now_us();
  AVFrame *f = av_frame_alloc();
  int idx = -1;
  for (int i = 0; i < g_enc_nsurf; i++)
    if (g_enc_mem[i] == buf)
      idx = i;
  if (g_enc_zero_copy && idx >= 0) {
    f->format = AV_PIX_FMT_VAAPI;
    f->width = w;
    f->height = h;
    f->data[3] = (uint8_t *)(uintptr_t)g_enc_surf[idx];
    f->buf[0] = av_buffer_create((uint8_t *)(uintptr_t)g_enc_surf[idx], 0, enc_noop_free, NULL, 0);
    f->hw_frames_ctx = av_buffer_ref(g_enc_frames);
  } else {
    AVFrame *sw = av_frame_alloc();
    sw->format = AV_PIX_FMT_NV12;
    sw->width = w;
    sw->height = h;
    sw->data[0] = buf;
    sw->data[1] = buf + (size_t)w * (size_t)h;
    sw->linesize[0] = w;
    sw->linesize[1] = w;
    if (av_hwframe_get_buffer(g_enc_frames, f, 0) < 0 || av_hwframe_transfer_data(f, sw, 0) < 0) {
      av_frame_free(&sw);
      av_frame_free(&f);
      fprintf(stderr, "[evdi-helper] encode: copy into a surface failed\n");
      pthread_mutex_unlock(&g_enc_mutex);
      return -1;
    }
    av_frame_free(&sw);
    g_enc_copied_n++;
  }
  f->pts = g_enc_pts++;
  if (g_enc_force_idr) {
    f->pict_type = AV_PICTURE_TYPE_I; /* forced I is an IDR in h264_vaapi */
    g_enc_force_idr = 0;
  }
  if (avcodec_send_frame(g_enc, f) < 0) {
    if (g_enc_zero_copy) {
      /* The driver took the surface but cannot encode from it: reopen on the copy path at the
         next frame and drop only this one, instead of ending the stream. */
      fprintf(stderr, "[evdi-helper] encode: send_frame failed on a user-pointer surface; "
                      "switching to one copy per frame\n");
      g_enc_zc_broken = 1;
      g_enc_reset_pending = 1;
      av_frame_free(&f);
      g_enc_sum_us += now_us() - t0;
      pthread_mutex_unlock(&g_enc_mutex);
      return 0;
    }
    fprintf(stderr, "[evdi-helper] encode: send_frame failed\n");
    ret = -1;
  }
  av_frame_free(&f);
  while (ret == 0) {
    int r = avcodec_receive_packet(g_enc, g_enc_pkt);
    if (r == AVERROR(EAGAIN) || r == AVERROR_EOF)
      break;
    if (r < 0) {
      fprintf(stderr, "[evdi-helper] encode: receive_packet failed\n");
      ret = -1;
      break;
    }
    g_enc_bytes += g_enc_pkt->size;
    if (emit(g_enc_pkt->data, g_enc_pkt->size) < 0)
      ret = -1;
    av_packet_unref(g_enc_pkt);
  }
  g_enc_sum_us += now_us() - t0;
  g_enc_n++;
  pthread_mutex_unlock(&g_enc_mutex);
  return ret;
}

#else /* USCREEN_NO_HELPER_ENCODE: same names, nothing encodes here */
#define ENC_SURFACES 3
static int g_enc_enabled = 0;
static int g_enc_qp = 24;
static pthread_mutex_t g_enc_mutex = PTHREAD_MUTEX_INITIALIZER;
static int g_enc_zero_copy = 0;
static volatile int g_enc_force_idr = 1;
static volatile int g_enc_reset_pending = 0;
static long long g_enc_n = 0, g_enc_sum_us = 0, g_enc_bytes = 0, g_enc_copied_n = 0;
static void enc_destroy_locked(void) {}
static void enc_destroy(void) {}
static int enc_encode(unsigned char *buf, int w, int h, unsigned char *bufs[ENC_SURFACES],
                      int (*emit)(const uint8_t *, int)) {
  (void)buf; (void)w; (void)h; (void)bufs; (void)emit;
  return -1;
}
#endif

/* The bytes the daemon's AVI demuxer skips to: everything up to and including "movi". */
static const unsigned char k_avi_head[] = "RIFF\xff\xff\xff\xff"
                                          "AVI "
                                          "LIST\xff\xff\xff\xff"
                                          "movi";
