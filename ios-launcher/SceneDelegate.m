#import <UIKit/UIKit.h>
#import <os/lock.h>

// SDL's UIKit backend keeps its OpenGL view on the EAGL context. On the
// current scene lifecycle that window is not exposed through the app
// delegate's `window` property, so use the context as the authoritative
// bridge when the guest has already created it.
extern void *SDL_GL_GetCurrentContext(void);

@interface ZenoniaSDLEAGLContext : NSObject
- (id)sdlView;
@end

typedef struct {
    int32_t kind;
    int64_t fingerID;
    float normalizedX;
    float normalizedY;
    double timestamp;
} ZenoniaNativeTouchEvent;

enum {
    ZenoniaTouchDown = 0,
    ZenoniaTouchMove = 1,
    ZenoniaTouchUp = 2,
};

static const NSUInteger ZenoniaTouchQueueCapacity = 256;
static ZenoniaNativeTouchEvent ZenoniaTouchQueue[256];
static NSUInteger ZenoniaTouchQueueHead;
static NSUInteger ZenoniaTouchQueueCount;
static os_unfair_lock ZenoniaTouchQueueLock = OS_UNFAIR_LOCK_INIT;

static void ZenoniaEnqueueTouchEvent(ZenoniaNativeTouchEvent event) {
    os_unfair_lock_lock(&ZenoniaTouchQueueLock);
    if (ZenoniaTouchQueueCount == ZenoniaTouchQueueCapacity) {
        // Prefer the newest input if the guest has been starved long enough
        // to fill the bridge. A later touch-up will still clear state.
        ZenoniaTouchQueueHead =
            (ZenoniaTouchQueueHead + 1) % ZenoniaTouchQueueCapacity;
        ZenoniaTouchQueueCount--;
    }
    NSUInteger tail =
        (ZenoniaTouchQueueHead + ZenoniaTouchQueueCount) % ZenoniaTouchQueueCapacity;
    ZenoniaTouchQueue[tail] = event;
    ZenoniaTouchQueueCount++;
    os_unfair_lock_unlock(&ZenoniaTouchQueueLock);
}

static void ZenoniaQueueTouch(int32_t kind, UITouch *touch, UIView *view) {
    if (!touch || !view || CGRectIsEmpty(view.bounds)) {
        return;
    }

    CGPoint point = [touch locationInView:view];
    ZenoniaNativeTouchEvent event = {
        .kind = kind,
        .fingerID = (int64_t)(intptr_t)(__bridge void *)touch,
        .normalizedX = (float)((point.x - CGRectGetMinX(view.bounds)) /
                               CGRectGetWidth(view.bounds)),
        .normalizedY = (float)((point.y - CGRectGetMinY(view.bounds)) /
                               CGRectGetHeight(view.bounds)),
        .timestamp = touch.timestamp,
    };

    ZenoniaEnqueueTouchEvent(event);
}

static void ZenoniaStartTouchReplayIfRequested(void) {
    NSString *script =
        NSProcessInfo.processInfo.environment[@"TOUCHHLE_Z3_TOUCH_REPLAY"];
    if (script.length == 0) {
        return;
    }

    NSUInteger accepted = 0;
    for (NSString *encodedEvent in [script componentsSeparatedByString:@","]) {
        NSArray<NSString *> *fields =
            [encodedEvent componentsSeparatedByString:@":"];
        if (fields.count != 5) {
            NSLog(@"Z3REPLAY rejected malformed event=%@", encodedEvent);
            continue;
        }

        NSInteger delayMilliseconds = fields[0].integerValue;
        int32_t kind = fields[1].intValue;
        int64_t fingerID = fields[2].longLongValue;
        float normalizedX = fields[3].floatValue;
        float normalizedY = fields[4].floatValue;
        if (delayMilliseconds < 0 ||
            kind < ZenoniaTouchDown || kind > ZenoniaTouchUp ||
            normalizedX < 0.0f || normalizedX > 1.0f ||
            normalizedY < 0.0f || normalizedY > 1.0f) {
            NSLog(@"Z3REPLAY rejected invalid event=%@", encodedEvent);
            continue;
        }

        dispatch_after(
            dispatch_time(DISPATCH_TIME_NOW,
                          (int64_t)delayMilliseconds * NSEC_PER_MSEC),
            dispatch_get_main_queue(), ^{
                ZenoniaNativeTouchEvent event = {
                    .kind = kind,
                    .fingerID = fingerID,
                    .normalizedX = normalizedX,
                    .normalizedY = normalizedY,
                    .timestamp = CACurrentMediaTime(),
                };
                ZenoniaEnqueueTouchEvent(event);
                NSLog(@"Z3REPLAY fired delay_ms=%ld kind=%d finger=%lld normalized=(%.4f, %.4f)",
                      (long)delayMilliseconds, kind, fingerID,
                      normalizedX, normalizedY);
            });
        accepted++;
    }
    NSLog(@"Z3REPLAY scheduled events=%lu", (unsigned long)accepted);
}

@interface ZenoniaTouchOverlay : UIView
@property(nonatomic) BOOL calibrationEnabled;
@property(nonatomic) CGPoint lastMappedPoint;
@property(nonatomic, copy) NSString *lastMappedLabel;
@end

@implementation ZenoniaTouchOverlay

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        self.backgroundColor = UIColor.clearColor;
        self.opaque = NO;
        self.userInteractionEnabled = YES;
        self.multipleTouchEnabled = YES;
        self.exclusiveTouch = YES;
        self.autoresizingMask =
            UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
        self.calibrationEnabled =
            [NSProcessInfo.processInfo.environment[@"TOUCHHLE_TOUCH_CALIBRATION"] boolValue];
    }
    return self;
}

- (void)queueTouches:(NSSet<UITouch *> *)touches kind:(int32_t)kind {
    for (UITouch *touch in touches) {
        ZenoniaQueueTouch(kind, touch, self);
    }
}

- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    (void)event;
    [self queueTouches:touches kind:ZenoniaTouchDown];
}

- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    (void)event;
    [self queueTouches:touches kind:ZenoniaTouchMove];
}

- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    (void)event;
    [self queueTouches:touches kind:ZenoniaTouchUp];
}

- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    (void)event;
    [self queueTouches:touches kind:ZenoniaTouchUp];
}

- (void)drawRect:(CGRect)rect {
    (void)rect;
    if (!self.calibrationEnabled) {
        return;
    }

    CGContextRef context = UIGraphicsGetCurrentContext();
    CGRect bounds = self.bounds;
    CGFloat contentWidth = CGRectGetHeight(bounds) * 1.5;
    CGRect content = CGRectMake(CGRectGetMidX(bounds) - contentWidth * 0.5,
                                CGRectGetMinY(bounds),
                                contentWidth,
                                CGRectGetHeight(bounds));
    CGContextSetStrokeColorWithColor(context, UIColor.systemYellowColor.CGColor);
    CGContextSetLineWidth(context, 1.0);
    CGContextStrokeRect(context, content);
    for (NSInteger index = 1; index < 3; index++) {
        CGFloat x = CGRectGetMinX(content) + CGRectGetWidth(content) * index / 3.0;
        CGFloat y = CGRectGetMinY(content) + CGRectGetHeight(content) * index / 3.0;
        CGContextMoveToPoint(context, x, CGRectGetMinY(content));
        CGContextAddLineToPoint(context, x, CGRectGetMaxY(content));
        CGContextMoveToPoint(context, CGRectGetMinX(content), y);
        CGContextAddLineToPoint(context, CGRectGetMaxX(content), y);
    }
    CGContextStrokePath(context);

    if (self.lastMappedLabel.length > 0) {
        CGContextSetFillColorWithColor(context, UIColor.systemRedColor.CGColor);
        CGContextFillEllipseInRect(context,
                                   CGRectMake(self.lastMappedPoint.x - 6.0,
                                              self.lastMappedPoint.y - 6.0,
                                              12.0,
                                              12.0));
        NSDictionary *attributes = @{
            NSFontAttributeName: [UIFont monospacedSystemFontOfSize:13.0
                                                       weight:UIFontWeightSemibold],
            NSForegroundColorAttributeName: UIColor.whiteColor,
            NSBackgroundColorAttributeName: [UIColor.blackColor colorWithAlphaComponent:0.7],
        };
        [self.lastMappedLabel drawAtPoint:CGPointMake(self.lastMappedPoint.x + 9.0,
                                                       self.lastMappedPoint.y - 8.0)
                         withAttributes:attributes];
    }
}

@end

@interface ZenoniaSceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic, strong) UIWindow *window;
@property(nonatomic, weak) UIWindowScene *windowScene;
- (BOOL)adoptSDLWindow;
@end

static void ZenoniaLogViewTree(UIView *view, NSUInteger depth) {
    if (!view || depth > 3) {
        return;
    }
    NSLog(@"Z3GEOM depth=%lu class=%@ frame=%@ bounds=%@ center=%@ transform=%@ scale=%.2f hidden=%d",
          (unsigned long)depth,
          NSStringFromClass(view.class),
          NSStringFromCGRect(view.frame),
          NSStringFromCGRect(view.bounds),
          NSStringFromCGPoint(view.center),
          NSStringFromCGAffineTransform(view.transform),
          view.contentScaleFactor,
          view.hidden);
    for (UIView *child in view.subviews) {
        ZenoniaLogViewTree(child, depth + 1);
    }
}

static void ZenoniaLogGeometry(UIWindow *window, UIWindowScene *scene, NSString *phase) {
    NSLog(@"Z3GEOM phase=%@ orientation=%ld screen=%@ scene=%@ windowFrame=%@ windowBounds=%@ key=%d hidden=%d root=%@",
          phase,
          (long)scene.interfaceOrientation,
          NSStringFromCGRect(UIScreen.mainScreen.bounds),
          NSStringFromCGRect(scene.coordinateSpace.bounds),
          NSStringFromCGRect(window.frame),
          NSStringFromCGRect(window.bounds),
          window.isKeyWindow,
          window.hidden,
          NSStringFromClass(window.rootViewController.class));
    ZenoniaLogViewTree(window.rootViewController.view, 0);
}

static void ZenoniaLogAllWindows(NSString *phase) {
    NSLog(@"Z3WINDOWS phase=%@ appWindows=%lu scenes=%lu",
          phase,
          (unsigned long)UIApplication.sharedApplication.windows.count,
          (unsigned long)UIApplication.sharedApplication.connectedScenes.count);
    for (UIWindow *window in UIApplication.sharedApplication.windows) {
        NSLog(@"Z3WINDOW phase=%@ window=%p class=%@ frame=%@ bounds=%@ scene=%@ key=%d hidden=%d root=%@ subviews=%lu",
              phase,
              window,
              NSStringFromClass(window.class),
              NSStringFromCGRect(window.frame),
              NSStringFromCGRect(window.bounds),
              window.windowScene,
              window.isKeyWindow,
              window.hidden,
              NSStringFromClass(window.rootViewController.class),
              (unsigned long)window.subviews.count);
        ZenoniaLogViewTree(window, 0);
    }
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class]) {
            continue;
        }
        for (UIWindow *window in ((UIWindowScene *)scene).windows) {
            NSLog(@"Z3SCENEWINDOW phase=%@ window=%p class=%@ scene=%@ key=%d hidden=%d root=%@ subviews=%lu",
                  phase,
                  window,
                  NSStringFromClass(window.class),
                  scene,
                  window.isKeyWindow,
                  window.hidden,
                  NSStringFromClass(window.rootViewController.class),
                  (unsigned long)window.subviews.count);
            ZenoniaLogViewTree(window, 0);
        }
    }
}

static UIWindow *ZenoniaCurrentSDLWindow(void) {
    ZenoniaSDLEAGLContext *context =
        (__bridge ZenoniaSDLEAGLContext *)SDL_GL_GetCurrentContext();
    UIView *view = (UIView *)[context sdlView];
    for (UIView *candidate = view; candidate; candidate = candidate.superview) {
        if ([candidate isKindOfClass:UIWindow.class]) {
            return (UIWindow *)candidate;
        }
    }
    return view.window;
}

static __weak UIView *ZenoniaCompositorGLView;
static __weak UIView *ZenoniaSurfaceA;
static __weak UIView *ZenoniaSurfaceB;
static __weak ZenoniaTouchOverlay *ZenoniaInputOverlay;

static void ZenoniaEnsureTouchOverlay(UIWindow *window) {
    if (!window) {
        return;
    }
    ZenoniaTouchOverlay *overlay = ZenoniaInputOverlay;
    if (!overlay || overlay.superview != window) {
        [overlay removeFromSuperview];
        overlay = [[ZenoniaTouchOverlay alloc] initWithFrame:window.bounds];
        overlay.tag = 0x5A34;
        [window addSubview:overlay];
        ZenoniaInputOverlay = overlay;
        NSLog(@"Z3TOUCH installed native touch overlay frame=%@ calibration=%d",
              NSStringFromCGRect(overlay.frame), overlay.calibrationEnabled);
    }
    overlay.frame = window.bounds;
    [window bringSubviewToFront:overlay];
}

static void ZenoniaCollectGLViews(UIView *view, NSMutableArray<UIView *> *views) {
    if (!view) {
        return;
    }
    if ([NSStringFromClass(view.class) isEqualToString:@"SDL_uikitopenglview"]) {
        [views addObject:view];
    }
    for (UIView *child in view.subviews) {
        ZenoniaCollectGLViews(child, views);
    }
}

static NSArray<UIView *> *ZenoniaGLViews(UIWindow *window) {
    NSMutableArray<UIView *> *views = [NSMutableArray array];
    // SDL owns the UIKit window and, on the current Simulator lifecycle,
    // installs SDL_uikitopenglview directly below the UIWindow before a root
    // view controller exists. Walking the window itself keeps that drawable
    // discoverable in both scene configurations.
    ZenoniaCollectGLViews(window, views);
    return views;
}

static UIWindow *ZenoniaFindSDLWindow(UIWindowScene *scene, UIWindow *fallback) {
    UIWindow *contextWindow = ZenoniaCurrentSDLWindow();
    if (contextWindow &&
        (contextWindow.windowScene == scene || contextWindow.windowScene == nil)) {
        return contextWindow;
    }
    if (fallback && ZenoniaGLViews(fallback).count > 0) {
        return fallback;
    }

    for (UIWindow *candidate in scene.windows) {
        if (ZenoniaGLViews(candidate).count > 0) {
            return candidate;
        }
    }

    for (UIWindow *candidate in UIApplication.sharedApplication.windows) {
        if (candidate.windowScene == scene && ZenoniaGLViews(candidate).count > 0) {
            return candidate;
        }
    }

    return fallback;
}

static UIWindowScene *ZenoniaForegroundWindowScene(void) {
    UIWindowScene *inactiveScene = nil;
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class]) {
            continue;
        }
        UIWindowScene *windowScene = (UIWindowScene *)scene;
        if (windowScene.activationState == UISceneActivationStateForegroundActive) {
            return windowScene;
        }
        if (!inactiveScene &&
            windowScene.activationState == UISceneActivationStateForegroundInactive) {
            inactiveScene = windowScene;
        }
    }
    return inactiveScene;
}

static BOOL ZenoniaRelayoutWindow(UIWindow *window, UIWindowScene *scene, NSString *phase) {
    if (!window || !scene) {
        return NO;
    }

    BOOL changed = NO;
    CGRect sceneBounds = scene.coordinateSpace.bounds;
    if (!CGRectEqualToRect(window.frame, sceneBounds)) {
        window.frame = sceneBounds;
        changed = YES;
    }
    UIViewController *controller = window.rootViewController;
    UIView *rootView = controller.view;
    if (rootView) {
        if (!CGRectEqualToRect(rootView.frame, window.bounds)) {
            rootView.frame = window.bounds;
            changed = YES;
        }
        rootView.autoresizingMask =
            UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    }

    for (UIView *view in ZenoniaGLViews(window)) {
        UIView *container = view.superview ?: rootView;
        if (container) {
            // Preserve any SDL orientation transform, but make the drawable
            // cover and remain centered in its current scene bounds.
            CGRect targetBounds = container.bounds;
            CGPoint targetCenter = CGPointMake(CGRectGetMidX(targetBounds),
                                               CGRectGetMidY(targetBounds));
            if (!CGRectEqualToRect(view.bounds, targetBounds)) {
                view.bounds = targetBounds;
                changed = YES;
            }
            if (!CGPointEqualToPoint(view.center, targetCenter)) {
                view.center = targetCenter;
                changed = YES;
            }
            view.autoresizingMask =
                UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
        }
    }

    if (changed) {
        for (UIView *view in ZenoniaGLViews(window)) {
            [view setNeedsLayout];
            [view layoutIfNeeded];
        }
        [rootView setNeedsLayout];
        [rootView layoutIfNeeded];
        [window setNeedsLayout];
        [window layoutIfNeeded];
        ZenoniaLogGeometry(window, scene, phase);
    }
    ZenoniaEnsureTouchOverlay(window);
    if ([NSProcessInfo.processInfo.environment[@"TOUCHHLE_Z3_GEOMETRY"] boolValue]) {
        ZenoniaLogGeometry(window, scene, phase);
    }
    if ([NSProcessInfo.processInfo.environment[@"TOUCHHLE_Z3_WINDOWS"] boolValue]) {
        ZenoniaLogAllWindows(phase);
    }
    return changed;
}

static BOOL ZenoniaAttachSDLWindowToScene(UIWindow *sdlWindow,
                                          UIWindowScene *windowScene,
                                          NSString *phase) {
    if (!sdlWindow || !windowScene) {
        return NO;
    }

    id delegate = windowScene.delegate;
    UIWindow *placeholderWindow = nil;
    if ([delegate isKindOfClass:ZenoniaSceneDelegate.class]) {
        ZenoniaSceneDelegate *sceneDelegate = (ZenoniaSceneDelegate *)delegate;
        placeholderWindow = sceneDelegate.window;
        sceneDelegate.windowScene = windowScene;
    }

    sdlWindow.windowScene = windowScene;
    sdlWindow.frame = windowScene.coordinateSpace.bounds;
    if ([delegate isKindOfClass:ZenoniaSceneDelegate.class]) {
        [(ZenoniaSceneDelegate *)delegate setWindow:sdlWindow];
    }
    if (placeholderWindow && placeholderWindow != sdlWindow) {
        placeholderWindow.hidden = YES;
    }
    [sdlWindow makeKeyAndVisible];
    ZenoniaRelayoutWindow(sdlWindow, windowScene, phase);
    NSLog(@"Z3CONTEXT attached SDL window=%p scene=%@ glViews=%lu",
          sdlWindow,
          windowScene,
          (unsigned long)ZenoniaGLViews(sdlWindow).count);
    return YES;
}

static void ZenoniaRememberCompositorView(UIWindow *window, NSString *phase) {
    if (ZenoniaCompositorGLView) {
        return;
    }
    NSArray<UIView *> *views = ZenoniaGLViews(window);
    if (views.count == 1) {
        ZenoniaCompositorGLView = views.firstObject;
        ZenoniaCompositorGLView.tag = 0x5A33;
        NSLog(@"Z3SURFACE phase=%@ remembered compositor=%p", phase, ZenoniaCompositorGLView);
    } else {
        NSLog(@"Z3SURFACE phase=%@ compositor capture deferred count=%lu",
              phase, (unsigned long)views.count);
    }
}

static void ZenoniaPreferCompositorView(UIWindow *window, NSString *phase) {
    NSArray<UIView *> *views = ZenoniaGLViews(window);
    UIView *compositor = ZenoniaCompositorGLView;
    if (!compositor || ![views containsObject:compositor]) {
        NSLog(@"Z3SURFACE phase=%@ missing compositor count=%lu",
              phase, (unsigned long)views.count);
        return;
    }
    for (UIView *view in views) {
        view.hidden = (view != compositor);
    }
    compositor.hidden = NO;
    [compositor.superview bringSubviewToFront:compositor];
    ZenoniaEnsureTouchOverlay(window);
    NSLog(@"Z3SURFACE phase=%@ compositor=%p count=%lu guestHidden=1",
          phase, compositor, (unsigned long)views.count);
}

/* Rust resolves these symbols dynamically so the touchHLE library remains
 * usable without the Zenonia launcher. Coordinates are normalized in the
 * key window that covers the presented compositor. */
__attribute__((used, visibility("default"))) int32_t
ZenoniaPollNativeTouchEvent(int32_t *kind,
                            int64_t *fingerID,
                            float *normalizedX,
                            float *normalizedY,
                            double *timestamp) {
    os_unfair_lock_lock(&ZenoniaTouchQueueLock);
    if (ZenoniaTouchQueueCount == 0) {
        os_unfair_lock_unlock(&ZenoniaTouchQueueLock);
        return 0;
    }
    ZenoniaNativeTouchEvent event = ZenoniaTouchQueue[ZenoniaTouchQueueHead];
    ZenoniaTouchQueueHead =
        (ZenoniaTouchQueueHead + 1) % ZenoniaTouchQueueCapacity;
    ZenoniaTouchQueueCount--;
    os_unfair_lock_unlock(&ZenoniaTouchQueueLock);

    *kind = event.kind;
    *fingerID = event.fingerID;
    *normalizedX = event.normalizedX;
    *normalizedY = event.normalizedY;
    *timestamp = event.timestamp;
    return 1;
}

__attribute__((used, visibility("default"))) void
ZenoniaReportMappedTouch(float normalizedX,
                         float normalizedY,
                         float guestX,
                         float guestY) {
    ZenoniaTouchOverlay *overlay = ZenoniaInputOverlay;
    if (!overlay.calibrationEnabled) {
        return;
    }
    overlay.lastMappedPoint = CGPointMake(CGRectGetMinX(overlay.bounds) +
                                              normalizedX * CGRectGetWidth(overlay.bounds),
                                          CGRectGetMinY(overlay.bounds) +
                                              normalizedY * CGRectGetHeight(overlay.bounds));
    overlay.lastMappedLabel =
        [NSString stringWithFormat:@"guest %.0f, %.0f", guestX, guestY];
    NSLog(@"Z3TOUCH mapped normalized=(%.4f, %.4f) guest=(%.2f, %.2f)",
          normalizedX, normalizedY, guestX, guestY);
    [overlay setNeedsDisplay];
}

static void ZenoniaShowSurface(UIWindow *window, NSUInteger index, NSString *phase) {
    NSArray<UIView *> *views = ZenoniaGLViews(window);
    if (!ZenoniaSurfaceA && views.count == 2) {
        ZenoniaSurfaceA = views[0];
        ZenoniaSurfaceB = views[1];
        NSLog(@"Z3SURFACE captured A=%p B=%p", ZenoniaSurfaceA, ZenoniaSurfaceB);
    }
    UIView *selected = index == 0 ? ZenoniaSurfaceA : ZenoniaSurfaceB;
    if (!selected) {
        NSLog(@"Z3SURFACE phase=%@ unable to select index=%lu count=%lu",
              phase, (unsigned long)index, (unsigned long)views.count);
        return;
    }
    for (UIView *view in views) {
        view.hidden = (view != selected);
    }
    selected.hidden = NO;
    [selected.superview bringSubviewToFront:selected];
    NSLog(@"Z3SURFACE phase=%@ selected=%lu view=%p",
          phase, (unsigned long)index, selected);
}

@implementation ZenoniaSceneDelegate

- (BOOL)adoptSDLWindow {
    id<UIApplicationDelegate> appDelegate = UIApplication.sharedApplication.delegate;
    UIWindow *sdlWindow = nil;
    if ([appDelegate respondsToSelector:@selector(window)]) {
        sdlWindow = appDelegate.window;
    }
    if (!self.windowScene) {
        return NO;
    }

    sdlWindow = ZenoniaFindSDLWindow(self.windowScene, sdlWindow);
    if (!sdlWindow) {
        return NO;
    }

    UIWindow *placeholderWindow = self.window;
    sdlWindow.windowScene = self.windowScene;
    sdlWindow.frame = self.windowScene.coordinateSpace.bounds;

    self.window = sdlWindow;
    if (placeholderWindow != sdlWindow) {
        placeholderWindow.hidden = YES;
    }
    [sdlWindow makeKeyAndVisible];
    ZenoniaRelayoutWindow(sdlWindow, self.windowScene, @"adopt");
    return YES;
}

- (void)scene:(UIScene *)scene
    willConnectToSession:(UISceneSession *)session
                  options:(UISceneConnectionOptions *)connectionOptions {
    (void)session;
    (void)connectionOptions;

    if (![scene isKindOfClass:UIWindowScene.class]) {
        return;
    }

    self.windowScene = (UIWindowScene *)scene;
    if (![self adoptSDLWindow]) {
        self.window = [[UIWindow alloc] initWithWindowScene:self.windowScene];
        self.window.frame = self.windowScene.coordinateSpace.bounds;
        self.window.backgroundColor = UIColor.blackColor;
        [self.window makeKeyAndVisible];
    }

    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.25 * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
        [self adoptSDLWindow];
        ZenoniaRememberCompositorView(self.window, @"after250ms");
    });
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.75 * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
        [self adoptSDLWindow];
        ZenoniaRememberCompositorView(self.window, @"after750ms");
    });

    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(2 * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
        if (self.window) {
            [self adoptSDLWindow];
            // The experimental direct EAGL surface is black on iOS 27 and can
            // wedge Simulator frame capture. Keep the compositor surface in
            // front; this is the path that has rendered the real game reliably.
            if (![NSProcessInfo.processInfo.environment[@"TOUCHHLE_Z3_KEEP_DIRECT"] boolValue]) {
                ZenoniaPreferCompositorView(self.window, @"compositor-after2s");
            }
            ZenoniaRelayoutWindow(self.window, self.windowScene, @"after2s");
        }
    });
    ZenoniaStartTouchReplayIfRequested();
}

- (void)sceneDidBecomeActive:(UIScene *)scene {
    if ([scene isKindOfClass:UIWindowScene.class]) {
        ZenoniaRelayoutWindow(self.window, (UIWindowScene *)scene, @"became-active");
    }
}

- (void)windowScene:(UIWindowScene *)windowScene
    didUpdateCoordinateSpace:(id<UICoordinateSpace>)previousCoordinateSpace
         interfaceOrientation:(UIInterfaceOrientation)previousInterfaceOrientation
              traitCollection:(UITraitCollection *)previousTraitCollection {
    (void)previousCoordinateSpace;
    (void)previousInterfaceOrientation;
    (void)previousTraitCollection;
    self.windowScene = windowScene;
    if (!ZenoniaRelayoutWindow(self.window, windowScene, @"geometry-updated")) {
        return;
    }
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.15 * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
        ZenoniaRelayoutWindow(self.window, windowScene, @"geometry-settled");
        ZenoniaPreferCompositorView(self.window, @"compositor-after-geometry");
    });
}

@end

/* Called before each presented frame. iOS can briefly lay the game view out
 * in portrait (for example while taking a screenshot or rotating between the
 * two landscape orientations). If that leaves the view portrait inside a
 * landscape scene, restore the landscape layout before the next frame. */
__attribute__((used, visibility("default"))) void ZenoniaHealDrawableLayout(UIView *view) {
    UIWindow *window = view.window;
    UIWindowScene *scene = window.windowScene ?: ZenoniaForegroundWindowScene();
    if (!window || !scene) {
        return;
    }
    CGSize sceneSize = scene.coordinateSpace.bounds.size;
    CGSize viewSize = view.bounds.size;
    BOOL sceneLandscape = sceneSize.width > sceneSize.height;
    BOOL viewLandscape = viewSize.width > viewSize.height;
    if (sceneLandscape != viewLandscape) {
        NSLog(@"Z3GEOM heal view=%@ scene=%@", NSStringFromCGSize(viewSize),
              NSStringFromCGSize(sceneSize));
        ZenoniaRelayoutWindow(window, scene, @"heal-before-present");
    }
}

/* Called synchronously by touchHLE immediately after SDL_CreateWindow and
 * before it creates an EAGL context. This ensures the drawable is born with
 * the active scene's landscape bounds instead of being resized afterward. */
__attribute__((used, visibility("default"))) void ZenoniaAdoptSDLWindow(void) {
    id<UIApplicationDelegate> appDelegate = UIApplication.sharedApplication.delegate;
    UIWindow *sdlWindow = nil;
    if ([appDelegate respondsToSelector:@selector(window)]) {
        sdlWindow = appDelegate.window;
    }

    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class] ||
            (scene.activationState != UISceneActivationStateForegroundActive &&
             scene.activationState != UISceneActivationStateForegroundInactive)) {
            continue;
        }

        UIWindowScene *windowScene = (UIWindowScene *)scene;
        sdlWindow = ZenoniaFindSDLWindow(windowScene, sdlWindow);
        id delegate = scene.delegate;
        if ([delegate isKindOfClass:ZenoniaSceneDelegate.class]) {
            [(ZenoniaSceneDelegate *)delegate adoptSDLWindow];
            return;
        }

        /* SDL's app delegate can prevent UIKit from instantiating the scene
         * delegate named in Info.plist. Attach the SDL window directly so the
         * EAGL drawable inherits the active scene's landscape coordinate space. */
        if (sdlWindow) {
            sdlWindow.windowScene = windowScene;
            sdlWindow.frame = windowScene.coordinateSpace.bounds;
            [sdlWindow makeKeyAndVisible];
            ZenoniaRelayoutWindow(sdlWindow, windowScene, @"direct-adopt");
            return;
        }
    }
}

/* Called from the EAGL thread immediately after SDL makes its native context
 * current. SDL_GL_GetCurrentContext() is thread-local, so this is the first
 * point at which the UIKit window can be recovered reliably. UIKit ownership
 * and scene attachment still happen on the main thread. */
__attribute__((used, visibility("default"))) void ZenoniaAdoptCurrentSDLWindow(void) {
    UIWindow *sdlWindow = ZenoniaCurrentSDLWindow();
    NSLog(@"Z3CONTEXT current SDL window=%p", sdlWindow);
    if (!sdlWindow) {
        return;
    }

    void (^adopt)(void) = ^{
        UIWindowScene *windowScene = ZenoniaForegroundWindowScene();
        if (!windowScene) {
            NSLog(@"Z3CONTEXT no foreground UIWindowScene for SDL window=%p", sdlWindow);
            return;
        }
        ZenoniaAttachSDLWindowToScene(sdlWindow, windowScene, @"context-adopt");
    };

    if ([NSThread isMainThread]) {
        adopt();
    } else {
        dispatch_async(dispatch_get_main_queue(), adopt);
    }
}
