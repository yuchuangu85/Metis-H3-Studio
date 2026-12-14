#import <AVFoundation/AVFoundation.h>
#import <AVKit/AVKit.h>
#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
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
