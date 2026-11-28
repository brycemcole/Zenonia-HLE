#import <Foundation/Foundation.h>
#import <OpenGLES/ES2/gl.h>
#import <UIKit/UIKit.h>

// SDL's static iOS support supplies the actual main() entry point. Keep this
// declaration here instead of depending on SDL's private headers: the Rust
// GLES1 compatibility layer needs the current UIKit drawable, but the launcher
// only links against the public SDL archive produced by Cargo.
extern void *SDL_GL_GetCurrentContext(void);
extern void *SDL_GL_GetCurrentWindow(void);

@interface ZenoniaSDLEAGLContext : NSObject
- (id)sdlView;
@end

@interface ZenoniaSDLUIKitOpenGLView : UIView
- (GLuint)drawableFramebuffer;
- (GLuint)drawableRenderbuffer;
- (void)setSDLWindow:(void *)window;
- (void)swapBuffers;
- (void)updateFrame;
- (int)backingWidth;
- (int)backingHeight;
@end

extern void ZenoniaHealDrawableLayout(UIView *view);

void UIKit_GL_BindCurrentDrawable(void) {
    @autoreleasepool {
        ZenoniaSDLEAGLContext *context =
            (__bridge ZenoniaSDLEAGLContext *)SDL_GL_GetCurrentContext();
        if (!context) {
            return;
        }

        ZenoniaSDLUIKitOpenGLView *view =
            (ZenoniaSDLUIKitOpenGLView *)[context sdlView];
        if (!view) {
            return;
        }

        GLuint framebuffer = [view drawableFramebuffer];
        GLuint renderbuffer = [view drawableRenderbuffer];
        glBindFramebuffer(GL_FRAMEBUFFER, framebuffer);
        glBindRenderbuffer(GL_RENDERBUFFER, renderbuffer);
    }
}

void UIKit_GL_PresentCurrentDrawable(void) {
    @autoreleasepool {
        ZenoniaSDLEAGLContext *context =
            (__bridge ZenoniaSDLEAGLContext *)SDL_GL_GetCurrentContext();
        if (!context) {
            return;
        }
        ZenoniaSDLUIKitOpenGLView *view =
            (ZenoniaSDLUIKitOpenGLView *)[context sdlView];
        if (!view) {
            return;
        }

        void *window = SDL_GL_GetCurrentWindow();
        if (!view.window && window) {
            [view setSDLWindow:NULL];
            [view setSDLWindow:window];
        }

        GLuint framebuffer = [view drawableFramebuffer];
        GLuint renderbuffer = [view drawableRenderbuffer];
        glBindFramebuffer(GL_FRAMEBUFFER, framebuffer);
        glBindRenderbuffer(GL_RENDERBUFFER, renderbuffer);
        [view swapBuffers];

        // Keep the drawable matched to the view so the next frame's viewport
        // is computed from the real on-screen size.
        ZenoniaHealDrawableLayout(view);
        CGFloat scale = view.contentScaleFactor;
        int expectedWidth = (int)lround(CGRectGetWidth(view.bounds) * scale);
        int expectedHeight = (int)lround(CGRectGetHeight(view.bounds) * scale);
        if (expectedWidth > 0 && expectedHeight > 0 &&
            (expectedWidth != [view backingWidth] ||
             expectedHeight != [view backingHeight])) {
            NSLog(@"Z3GEOM resync drawable %dx%d -> %dx%d", [view backingWidth],
                  [view backingHeight], expectedWidth, expectedHeight);
            [view updateFrame];
        }
    }
}

// Xcode needs one native compilation unit to produce an application binary.
// Rebuilding this object also makes Xcode relink when the externally-built
// Rust archive changes.
void Zenonia3ModernLinkerAnchor(void) {}
