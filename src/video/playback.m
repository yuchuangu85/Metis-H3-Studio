// The inline player requires the main thread and a running main run loop.
// Run in a standalone process, without NSApplication or a window.
#import "../../native/media.m"
#include <assert.h>

static void waitFor(const char *stage, BOOL (^ready)(void)) {
  double deadline = CACurrentMediaTime() + 5;
  for (;;) {
    @autoreleasepool {
      if (ready()) return;
      if (CACurrentMediaTime() >= deadline) {
        fprintf(stderr, "AVPlayer timed out: %s\n", stage);
        exit(1);
      }
      [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.005]];
    }
  }
}

static void *openClip(const char *path) {
  void *video = metis_video_open(path);
  assert(video);
  metis_video_set_muted(video, 1);
  assert(metis_inline_video(video).player.muted);
  waitFor("metadata", ^BOOL {
    assert(!metis_video_failed(video));
    return metis_video_duration(video) > 0 && metis_video_fps(video) > 0;
  });
  assert(fabs(metis_video_duration(video) - 10.0 / 24.0) < 0.002);
  assert(fabs(metis_video_fps(video) - 24.0) < 0.01);
  assert(metis_video_time(video) == 0 && !metis_video_ended(video));
  return video;
}

static void checkFrame(void *video, double target, BOOL playing) {
  waitFor(playing ? "playing frame" : "paused frame", ^BOOL {
    assert(!metis_video_failed(video));
    if (playing ? metis_video_time(video) < target
                : fabs(metis_video_time(video) - target) > 0.002)
      return NO;
    void *frame = NULL;
    int copied = playing ? metis_video_copy_frame(video, &frame)
                         : metis_video_copy_frame_at_time(video, target, &frame);
    if (!copied) return NO;
    assert(frame && CVPixelBufferGetWidth(frame) == 64 && CVPixelBufferGetHeight(frame) == 64);
    CVPixelBufferRelease(frame);
    return YES;
  });
}

int main(int argc, char **argv) {
  assert(argc == 4);
  __weak MetisInlineVideo *previous;
  __weak AVPlayer *player;
  __weak AVPlayerItem *item;
  __weak AVPlayerItemVideoOutput *output;
  @autoreleasepool {
    void *video = openClip(argv[1]);
    previous = metis_inline_video(video);
    player = previous.player;
    item = previous.item;
    output = previous.output;
    checkFrame(video, 0, NO);
    metis_video_play(video);
    checkFrame(video, 0.04, YES);
    metis_video_pause(video);
    double paused = metis_video_time(video);
    [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.1]];
    assert(!metis_video_ended(video) && fabs(metis_video_time(video) - paused) < 0.005);
    double target = paused < 0.15 ? 0.25 : 0.08;
    metis_video_seek(video, target);
    checkFrame(video, target, NO);
    fprintf(stderr, "AVPlayer: %.6f s, %.2f fps, paused %.4f s, sought %.4f s\n",
            metis_video_duration(video), metis_video_fps(video), paused, metis_video_time(video));
    metis_video_play(video);
    waitFor("end notification", ^BOOL { return metis_video_ended(video); });
    metis_video_seek(video, 0);
    assert(!metis_video_ended(video));
    checkFrame(video, 0, NO);
    metis_video_play(video);
    checkFrame(video, 0.04, YES);
    metis_video_close(video);
  }
  // Start the replacement before polling the old weak references. Alternate
  // playback and an outstanding seek; both are common when browsing clips.
  const int replacements = 8;
  for (int i = 0; i < replacements; ++i) {
    // Opening the next player may process callbacks from the previous one.
    // Drain their autoreleases before checking for retained ownership.
    void *next;
    @autoreleasepool {
      next = openClip(argv[2 - i % 2]);
      checkFrame(next, 0, NO);
    }
    @autoreleasepool {
      waitFor("previous wrapper release", ^BOOL { return !previous; });
      waitFor("previous player release", ^BOOL { return !player; });
      waitFor("previous item release", ^BOOL { return !item; });
      waitFor("previous output release", ^BOOL { return !output; });
      previous = metis_inline_video(next);
      player = previous.player;
      item = previous.item;
      output = previous.output;
      assert(previous && player && item && output);
      if (i % 2) {
        metis_video_seek(next, 0.25);
      } else {
        metis_video_play(next);
        checkFrame(next, 0.04, YES);
      }
      metis_video_close(next);
    }
  }
  @autoreleasepool {
    waitFor("final clip release", ^BOOL { return !previous && !player && !item && !output; });
    void *bad = metis_video_open(argv[3]);
    assert(bad);
    previous = metis_inline_video(bad);
    player = previous.player;
    item = previous.item;
    output = previous.output;
    waitFor("invalid clip rejection", ^BOOL { return metis_video_failed(bad); });
    metis_video_close(bad);
  }
  @autoreleasepool {
    waitFor("failed clip release", ^BOOL { return !previous && !player && !item && !output; });
  }
  fprintf(stderr, "AVPlayer: initial clip, %d replacements and invalid clip released (wrapper/player/item/output)\n", replacements);
  return 0;
}
