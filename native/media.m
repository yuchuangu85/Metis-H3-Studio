#import <AVFoundation/AVFoundation.h>
#import <AVKit/AVKit.h>
#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#import <QuartzCore/QuartzCore.h>
#import <Vision/Vision.h>

static int metis_write_gray_png_impl(const char *path, uint32_t w, uint32_t h,
                                     const uint8_t *bytes) {
  if (!path || !bytes || w == 0 || h == 0)
    return 1;
  CGColorSpaceRef space = CGColorSpaceCreateDeviceGray();
  if (!space)
    return 2;
  CFDataRef data = CFDataCreate(kCFAllocatorDefault, bytes, (CFIndex)w * (CFIndex)h);
  CGDataProviderRef provider = data ? CGDataProviderCreateWithCFData(data) : NULL;
  CGImageRef img = provider ? CGImageCreate(w, h, 8, 8, w, space,
                                            (CGBitmapInfo)kCGImageAlphaNone,
                                            provider, NULL, true,
                                            kCGRenderingIntentDefault)
                            : NULL;
  if (provider)
    CGDataProviderRelease(provider);
  if (data)
    CFRelease(data);
  CGColorSpaceRelease(space);
  if (!img)
    return 3;
  NSURL *dst = [NSURL fileURLWithFileSystemRepresentation:path
                                              isDirectory:NO
                                            relativeToURL:nil];
  CGImageDestinationRef writer =
      CGImageDestinationCreateWithURL((__bridge CFURLRef)dst, CFSTR("public.png"), 1, NULL);
  int rc = 4;
  if (writer) {
    CGImageDestinationAddImage(writer, img, NULL);
    rc = CGImageDestinationFinalize(writer) ? 0 : 5;
    CFRelease(writer);
  }
  CGImageRelease(img);
  return rc;
}

int metis_write_gray_png(const char *path, uint32_t w, uint32_t h,
                         const uint8_t *bytes) {
  @autoreleasepool {
    return metis_write_gray_png_impl(path, w, h, bytes);
  }
}

// Detect face or human bounding boxes using Apple Vision on a still image or
// sampled frames of a video, and write the padded union mask as a grayscale PNG.
// Returns 0 if at least one detection was written, 2 if no subject was found,
// or another non-zero code on media/IO failure.
int metis_detect_subject_mask(const char *srcPath, int faceOnly,
                              const char *outPath) {
  @autoreleasepool {
    if (!srcPath || !outPath)
      return 1;
    NSURL *url = [NSURL fileURLWithFileSystemRepresentation:srcPath
                                                isDirectory:NO
                                              relativeToURL:nil];
    NSString *ext = url.pathExtension.lowercaseString;
    BOOL isImage = [ext isEqualToString:@"png"] ||
                   [ext isEqualToString:@"jpg"] ||
                   [ext isEqualToString:@"jpeg"];
    NSMutableArray *frames = [NSMutableArray array];
    if (isImage) {
      CGImageSourceRef source =
          CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
      if (!source)
        return 3;
      // Honour EXIF orientation before detection so Vision boxes and the mask
      // canvas share the same upright geometry as FFmpeg's auto-rotated frames.
      NSUInteger maxSide = 4096;
      CFDictionaryRef props = CGImageSourceCopyPropertiesAtIndex(source, 0, NULL);
      if (props) {
        NSNumber *pw = (__bridge NSNumber *)CFDictionaryGetValue(
            props, kCGImagePropertyPixelWidth);
        NSNumber *ph = (__bridge NSNumber *)CFDictionaryGetValue(
            props, kCGImagePropertyPixelHeight);
        if (pw && ph && pw.unsignedIntegerValue > 0 && ph.unsignedIntegerValue > 0) {
          maxSide = MAX(pw.unsignedIntegerValue, ph.unsignedIntegerValue);
        }
        CFRelease(props);
      }
      NSDictionary *opts = @{
        (id)kCGImageSourceCreateThumbnailFromImageAlways : @YES,
        (id)kCGImageSourceCreateThumbnailWithTransform : @YES,
        (id)kCGImageSourceThumbnailMaxPixelSize : @(maxSide),
      };
      CGImageRef frame = CGImageSourceCreateThumbnailAtIndex(
          source, 0, (__bridge CFDictionaryRef)opts);
      CFRelease(source);
      if (!frame)
        return 3;
      [frames addObject:(__bridge id)frame];
      CGImageRelease(frame);
    } else {
      AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
      double duration = CMTimeGetSeconds(asset.duration);
      if (!isfinite(duration) || duration <= 0 ||
          ![asset tracksWithMediaType:AVMediaTypeVideo].count)
        return 3;
      AVAssetImageGenerator *gen =
          [AVAssetImageGenerator assetImageGeneratorWithAsset:asset];
      gen.appliesPreferredTrackTransform = YES;
      gen.maximumSize = CGSizeMake(1280, 1280);
      int samples = 5;
      for (int i = 0; i < samples; i++) {
        double t = samples == 1 ? 0.0 : duration * (double)i / (double)(samples - 1) * 0.98;
        CMTime time = CMTimeMakeWithSeconds(t, 600);
        CGImageRef frame = [gen copyCGImageAtTime:time actualTime:NULL error:NULL];
        if (frame) {
          [frames addObject:(__bridge id)frame];
          CGImageRelease(frame);
        }
      }
      if (!frames.count)
        return 3;
    }

    NSMutableArray<NSValue *> *boxes = [NSMutableArray array];
    for (id item in frames) {
      CGImageRef frame = (__bridge CGImageRef)item;
      VNImageRequestHandler *handler =
          [[VNImageRequestHandler alloc] initWithCGImage:frame options:@{}];
      if (faceOnly) {
        VNDetectFaceRectanglesRequest *req =
            [[VNDetectFaceRectanglesRequest alloc] init];
        NSError *err = nil;
        if ([handler performRequests:@[ req ] error:&err] && req.results.count) {
          for (VNFaceObservation *obs in req.results) {
            [boxes addObject:[NSValue valueWithRect:NSRectFromCGRect(obs.boundingBox)]];
          }
        }
      } else {
        VNDetectHumanRectanglesRequest *req =
            [[VNDetectHumanRectanglesRequest alloc] init];
        req.upperBodyOnly = NO;
        NSError *err = nil;
        if ([handler performRequests:@[ req ] error:&err] && req.results.count) {
          for (VNHumanObservation *obs in req.results) {
            [boxes addObject:[NSValue valueWithRect:NSRectFromCGRect(obs.boundingBox)]];
          }
        } else {
          // Fall back to upper-body detection for portraits and half-body shots.
          VNDetectHumanRectanglesRequest *upper =
              [[VNDetectHumanRectanglesRequest alloc] init];
          upper.upperBodyOnly = YES;
          NSError *uerr = nil;
          if ([handler performRequests:@[ upper ] error:&uerr] && upper.results.count) {
            for (VNHumanObservation *obs in upper.results) {
              [boxes addObject:[NSValue valueWithRect:NSRectFromCGRect(obs.boundingBox)]];
            }
          }
        }
      }
    }
    if (!boxes.count)
      return 2;

    CGImageRef first = (__bridge CGImageRef)frames.firstObject;
    uint32_t width = (uint32_t)CGImageGetWidth(first);
    uint32_t height = (uint32_t)CGImageGetHeight(first);
    if (!width || !height)
      return 4;

    CGColorSpaceRef space = CGColorSpaceCreateDeviceGray();
    CGContextRef ctx = CGBitmapContextCreate(
        NULL, width, height, 8, width, space, (CGBitmapInfo)kCGImageAlphaNone);
    CGColorSpaceRelease(space);
    if (!ctx)
      return 4;
    CGContextSetGrayFillColor(ctx, 0.0, 1.0);
    CGContextFillRect(ctx, CGRectMake(0, 0, width, height));
    // Vision bounding boxes use bottom-left normalized coordinates (matching CoreGraphics).
    CGContextSetGrayFillColor(ctx, 1.0, 1.0);
    for (NSValue *val in boxes) {
      CGRect b = NSRectToCGRect(val.rectValue);
      CGFloat padX = b.size.width * (faceOnly ? 0.35 : 0.12);
      CGFloat padY = b.size.height * (faceOnly ? 0.45 : 0.10);
      CGRect expanded = CGRectInset(b, -padX, -padY);
      expanded = CGRectIntersection(expanded, CGRectMake(0, 0, 1, 1));
      if (!CGRectIsEmpty(expanded)) {
        CGRect pxRect = CGRectMake(expanded.origin.x * width,
                                   expanded.origin.y * height,
                                   expanded.size.width * width,
                                   expanded.size.height * height);
        CGContextFillRect(ctx, pxRect);
      }
    }
    CGImageRef mask = CGBitmapContextCreateImage(ctx);
    CGContextRelease(ctx);
    if (!mask)
      return 4;
    NSURL *dst = [NSURL fileURLWithFileSystemRepresentation:outPath
                                                isDirectory:NO
                                              relativeToURL:nil];
    CGImageDestinationRef writer =
        CGImageDestinationCreateWithURL((__bridge CFURLRef)dst, CFSTR("public.png"), 1, NULL);
    int rc = 5;
    if (writer) {
      CGImageDestinationAddImage(writer, mask, NULL);
      rc = CGImageDestinationFinalize(writer) ? 0 : 6;
      CFRelease(writer);
    }
    CGImageRelease(mask);
    return rc;
  }
}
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
  [[NSNotificationCenter defaultCenter] removeObserver:video];
  [video.player pause];
  [video.item cancelPendingSeeks];
  [video.item removeOutput:video.output];
  [video.player replaceCurrentItemWithPlayerItem:nil];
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
             toleranceAfter:kCMTimeZero];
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
