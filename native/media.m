#import <AVFoundation/AVFoundation.h>
#import <AVKit/AVKit.h>
#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#import <QuartzCore/QuartzCore.h>
// Called off the UI thread. This checks decodability at the start, not all
// frames.
int metis_image_size(const char *path, uint32_t *w, uint32_t *h) {
  @autoreleasepool {
    NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
    CGImageSourceRef source = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
    if (!source) return 1;
    NSString *type = (__bridge NSString *)CGImageSourceGetType(source);
    NSDictionary *properties = CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(source, 0, NULL));
    BOOL ok = [type isEqual:@"public.png"] || [type isEqual:@"public.jpeg"];
    *w = [properties[(__bridge NSString *)kCGImagePropertyPixelWidth] unsignedIntValue];
    *h = [properties[(__bridge NSString *)kCGImagePropertyPixelHeight] unsignedIntValue];
    CFRelease(source);
    return (ok && *w && *h) ? 0 : 1;
  }
}

int metis_check_media(const char *path, int image, int requireAudio, unsigned width,
                      unsigned height, const char *previewPath) {
  @autoreleasepool {
    NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path
                                                isDirectory:NO
                                              relativeToURL:nil];
    CGImageRef frame = NULL;
    if (image) {
      CGImageSourceRef source =
          CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
      if (!source)
        return 1;
      if (CGImageSourceGetStatus(source) == kCGImageStatusComplete &&
          [(__bridge NSString *)CGImageSourceGetType(source)
              isEqual:@"public.png"])
        frame = CGImageSourceCreateImageAtIndex(
            source, 0, (__bridge CFDictionaryRef) @{
              (__bridge NSString *)kCGImageSourceShouldCacheImmediately : @YES
            });
      CFRelease(source);
    } else {
      AVURLAsset *asset = [AVURLAsset
          URLAssetWithURL:url
                  options:@{
                    AVURLAssetPreferPreciseDurationAndTimingKey : @YES
                  }];
      if (!asset.playable || !isfinite(CMTimeGetSeconds(asset.duration)) ||
          CMTimeGetSeconds(asset.duration) <= 0 ||
          ![asset tracksWithMediaType:AVMediaTypeVideo].count)
        return 2;
      if (requireAudio && ![asset tracksWithMediaType:AVMediaTypeAudio].count)
        return 3;
      AVAssetImageGenerator *gen =
          [AVAssetImageGenerator assetImageGeneratorWithAsset:asset];
      frame = [gen copyCGImageAtTime:kCMTimeZero actualTime:NULL error:NULL];
    }
    if (!frame)
      return 4;
    BOOL correct = (width == 0 || CGImageGetWidth(frame) == width) &&
                   (height == 0 || CGImageGetHeight(frame) == height);
    if (correct && previewPath) {
      size_t w = CGImageGetWidth(frame), h = CGImageGetHeight(frame);
      double scale = MIN(1., 320. / MAX(w, h));
      size_t tw = MAX(1, (size_t)(w * scale)), th = MAX(1, (size_t)(h * scale));
      CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
      CGContextRef ctx =
          CGBitmapContextCreate(NULL, tw, th, 8, 0, space,
                                (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
      CGColorSpaceRelease(space);
      if (ctx) {
        CGContextSetInterpolationQuality(ctx, kCGInterpolationHigh);
        CGContextDrawImage(ctx, CGRectMake(0, 0, tw, th), frame);
        CGImageRef mini = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        if (mini) {
          NSURL *dst = [NSURL fileURLWithFileSystemRepresentation:previewPath
                                                      isDirectory:NO
                                                    relativeToURL:nil];
          CGImageDestinationRef writer = CGImageDestinationCreateWithURL(
              (__bridge CFURLRef)dst, CFSTR("public.jpeg"), 1, NULL);
          if (writer) {
            CGImageDestinationAddImage(writer, mini, NULL);
            CGImageDestinationFinalize(writer);
            CFRelease(writer);
          }
          CGImageRelease(mini);
        }
      }
    }
    CGImageRelease(frame);
    return correct ? 0 : 5;
  }
}
// A reusable native player belonging to this application. Retain only while
// open.
@interface MetisPreview : NSObject <NSWindowDelegate>
@property(nonatomic, strong) NSWindow *window;
@property(nonatomic, strong) AVPlayerView *playerView;
@end
static MetisPreview *preview;
@implementation MetisPreview
- (void)windowWillClose:(NSNotification *)notification {
  [self.playerView.player pause];
  self.playerView.player = nil;
  self.window.delegate = nil;
  preview = nil;
}
@end
void metis_play(const char *path) {
  NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path
                                              isDirectory:NO
                                            relativeToURL:nil];
  if (!preview) {
    preview = [MetisPreview new];
    NSWindow *w =
        [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 800, 480)
                                    styleMask:NSWindowStyleMaskTitled |
                                              NSWindowStyleMaskClosable |
                                              NSWindowStyleMaskResizable
                                      backing:NSBackingStoreBuffered
                                        defer:NO];
    w.releasedWhenClosed = NO;
    preview.window = w;
    w.delegate = preview;
    preview.playerView =
        [[AVPlayerView alloc] initWithFrame:w.contentView.bounds];
    preview.playerView.controlsStyle = AVPlayerViewControlsStyleFloating;
    w.contentView = preview.playerView;
    [w center];
  }
  preview.window.title = url.lastPathComponent;
  preview.playerView.player = [AVPlayer playerWithURL:url];
  [preview.window makeKeyAndOrderFront:nil];
  [preview.playerView.player play];
}

// Inline preview playback owned by the Rust UI. The item video output lets
// GPUI paint decoded frames through its CVPixelBuffer surface path while the
// same AVPlayer supplies the audio. Every call is made on the main thread.
@interface MetisInlineVideo : NSObject
@property(nonatomic, strong) AVPlayer *player;
@property(nonatomic, strong) AVPlayerItem *item;
@property(nonatomic, strong) AVPlayerItemVideoOutput *output;
@property(nonatomic, assign) BOOL ended;
@property(nonatomic, assign) double cachedFrameRate;
@end
@implementation MetisInlineVideo
- (instancetype)initWithURL:(NSURL *)url {
  self = [super init];
  if (!self) return nil;
  _item = [AVPlayerItem playerItemWithURL:url];
  _output = [[AVPlayerItemVideoOutput alloc]
      initWithPixelBufferAttributes:@{
        (__bridge NSString *)kCVPixelBufferPixelFormatTypeKey :
            @(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange)
      }];
  [_item addOutput:_output];
  _player = [AVPlayer playerWithPlayerItem:_item];
  _player.actionAtItemEnd = AVPlayerActionAtItemEndPause;
  [[NSNotificationCenter defaultCenter]
      addObserver:self
         selector:@selector(itemDidEnd:)
             name:AVPlayerItemDidPlayToEndTimeNotification
           object:_item];
  return self;
}
- (void)itemDidEnd:(NSNotification *)notification {
  self.ended = YES;
}
- (void)dealloc {
  [[NSNotificationCenter defaultCenter] removeObserver:self];
}
@end

static MetisInlineVideo *metis_inline_video(void *handle) {
  return (__bridge MetisInlineVideo *)handle;
}

void *metis_video_open(const char *path) {
  NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path
                                              isDirectory:NO
                                            relativeToURL:nil];
  if (!url) return NULL;
  MetisInlineVideo *video = [[MetisInlineVideo alloc] initWithURL:url];
  return (__bridge_retained void *)video;
}

void metis_video_close(void *handle) {
  if (!handle) return;
  MetisInlineVideo *video = (__bridge_transfer MetisInlineVideo *)handle;
  [video.player pause];
  video.player = nil;
  video.item = nil;
  video.output = nil;
}

void metis_video_play(void *handle) {
  MetisInlineVideo *video = metis_inline_video(handle);
  if (video) [video.player play];
}

void metis_video_pause(void *handle) {
  MetisInlineVideo *video = metis_inline_video(handle);
  if (video) [video.player pause];
}

void metis_video_seek(void *handle, double seconds) {
  MetisInlineVideo *video = metis_inline_video(handle);
  if (!video) return;
  video.ended = NO;
  CMTime target = CMTimeMakeWithSeconds(seconds, 600);
  [video.player seekToTime:target
            toleranceBefore:kCMTimeZero
             toleranceAfter:kCMTimeZero
          completionHandler:nil];
}

void metis_video_set_muted(void *handle, int muted) {
  MetisInlineVideo *video = metis_inline_video(handle);
  if (video) video.player.muted = muted != 0;
}

double metis_video_time(void *handle) {
  MetisInlineVideo *video = metis_inline_video(handle);
  if (!video) return 0;
  double seconds = CMTimeGetSeconds(video.player.currentTime);
  return isfinite(seconds) ? seconds : 0;
}

double metis_video_duration(void *handle) {
  MetisInlineVideo *video = metis_inline_video(handle);
  if (!video) return 0;
  CMTime duration = video.player.currentItem.duration;
  double seconds = CMTimeGetSeconds(duration);
  return isfinite(seconds) && seconds > 0 ? seconds : 0;
}

double metis_video_fps(void *handle) {
  MetisInlineVideo *video = metis_inline_video(handle);
  if (!video) return 0;
  if (video.cachedFrameRate <= 0) {
    AVAssetTrack *track = [[video.player.currentItem.asset
        tracksWithMediaType:AVMediaTypeVideo] firstObject];
    if (track && track.nominalFrameRate > 0) {
      video.cachedFrameRate = track.nominalFrameRate;
    }
  }
  return video.cachedFrameRate;
}

int metis_video_ended(void *handle) {
  MetisInlineVideo *video = metis_inline_video(handle);
  return video && video.ended ? 1 : 0;
}

int metis_video_failed(void *handle) {
  MetisInlineVideo *video = metis_inline_video(handle);
  return video && video.player.currentItem.status == AVPlayerItemStatusFailed
             ? 1
             : 0;
}

int metis_video_copy_frame(void *handle, void **frame) {
  if (!frame) return 0;
  *frame = NULL;
  MetisInlineVideo *video = metis_inline_video(handle);
  if (!video) return 0;
  CMTime itemTime = [video.output itemTimeForHostTime:CACurrentMediaTime()];
  if (![video.output hasNewPixelBufferForItemTime:itemTime]) return 0;
  CVPixelBufferRef buffer = [video.output
      copyPixelBufferForItemTime:itemTime
              itemTimeForDisplay:NULL];
  if (!buffer) return 0;
  *frame = buffer;
  return 1;
}

int metis_video_copy_frame_at_time(void *handle, double seconds, void **frame) {
  if (!frame) return 0;
  *frame = NULL;
  MetisInlineVideo *video = metis_inline_video(handle);
  if (!video) return 0;
  CMTime itemTime = CMTimeMakeWithSeconds(seconds, 600);
  CVPixelBufferRef buffer = [video.output
      copyPixelBufferForItemTime:itemTime
              itemTimeForDisplay:NULL];
  if (!buffer) return 0;
  *frame = buffer;
  return 1;
}
