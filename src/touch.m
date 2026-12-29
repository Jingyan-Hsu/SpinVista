#import <AppKit/AppKit.h>
#import <objc/runtime.h>

// Build with older SDKs too. Only call these selectors on macOS 27 or later.
#if __MAC_OS_X_VERSION_MAX_ALLOWED < 270000
@interface NSPanGestureRecognizer (ZulfTouchCounts)
@property NSInteger minimumNumberOfTouches;
@property NSInteger maximumNumberOfTouches;
@end
#endif

// AppKit points, relative to the top left of winit's content view.
extern void zulf_input(int kind, double x, double y, double dx, double dy);
@interface ZulfGestures : NSObject <NSGestureRecognizerDelegate>
@property (weak) NSPanGestureRecognizer *scroll;
@end

@implementation ZulfGestures
- (BOOL)gestureRecognizer:(NSGestureRecognizer *)g shouldReceiveTouch:(NSTouch *)t {
    return t.type == NSTouchTypeDirect;
}
- (BOOL)gestureRecognizer:(NSGestureRecognizer *)g shouldAttemptToRecognizeWithEvent:(NSEvent *)e {
    // Leave conventional mouse and trackpad events to winit.
    return e.type == NSEventTypeDirectTouch || e.type == NSEventTypeGesture;
}
- (void)handle:(NSGestureRecognizer *)g {
    NSView *v = g.view;
    NSPoint p = [g locationInView:v];
    if (!v.isFlipped) p.y = NSHeight(v.bounds) - p.y;
    if ([g isKindOfClass:NSClickGestureRecognizer.class]) {
        zulf_input(0,p.x,p.y,0,0);
        return;
    }
    if ([g isKindOfClass:NSMagnificationGestureRecognizer.class]) {
        NSMagnificationGestureRecognizer *pinch = (NSMagnificationGestureRecognizer *)g;
        if (g.state == NSGestureRecognizerStateChanged) {
            zulf_input(6,p.x,p.y,1 + pinch.magnification,0);
            pinch.magnification = 0;
        }
        return;
    }
    NSPanGestureRecognizer *pan = (NSPanGestureRecognizer *)g;
    NSPoint d = [pan translationInView:v];
    if (!v.isFlipped) d.y = -d.y;
    if (pan == self.scroll) {
        if (g.state == NSGestureRecognizerStateChanged || g.state == NSGestureRecognizerStateBegan)
            zulf_input(4,p.x,p.y,d.x,d.y);
        [pan setTranslation:NSZeroPoint inView:v];
        return;
    }
    switch (g.state) {
        case NSGestureRecognizerStateBegan: zulf_input(1,p.x,p.y,d.x,d.y); break;
        case NSGestureRecognizerStateChanged: zulf_input(2,p.x,p.y,0,0); break;
        case NSGestureRecognizerStateEnded: zulf_input(3,p.x,p.y,0,0); break;
        case NSGestureRecognizerStateCancelled: zulf_input(5,p.x,p.y,0,0); break;
        default: break;
    }
}
@end

void zulf_install(void *ptr) {
    if (@available(macOS 27.0, *)) {
        NSView *view = (__bridge NSView *)ptr;
        static char key;
        if (objc_getAssociatedObject(view,&key)) return;
        ZulfGestures *target = [ZulfGestures new];
        objc_setAssociatedObject(view,&key,target,OBJC_ASSOCIATION_RETAIN_NONATOMIC);
        view.allowedTouchTypes |= NSTouchTypeMaskDirect;
        NSClickGestureRecognizer *tap = [[NSClickGestureRecognizer alloc] initWithTarget:target action:@selector(handle:)];
        NSPanGestureRecognizer *drag = [[NSPanGestureRecognizer alloc] initWithTarget:target action:@selector(handle:)];
        NSPanGestureRecognizer *scroll = [[NSPanGestureRecognizer alloc] initWithTarget:target action:@selector(handle:)];
        target.scroll = scroll;
        drag.minimumNumberOfTouches = drag.maximumNumberOfTouches = 1;
        scroll.minimumNumberOfTouches = scroll.maximumNumberOfTouches = 2;
        NSMagnificationGestureRecognizer *pinch = [[NSMagnificationGestureRecognizer alloc] initWithTarget:target action:@selector(handle:)];
        pinch.delaysMagnificationEvents = YES;
        for (NSGestureRecognizer *g in @[tap,drag,scroll,pinch]) {
            g.delegate = target;
            g.allowedTouchTypes = NSTouchTypeMaskDirect;
            g.delaysPrimaryMouseButtonEvents = YES;
            [view addGestureRecognizer:g];
        }
    }
}
