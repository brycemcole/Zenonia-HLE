#import <UIKit/UIKit.h>

@interface ZenoniaNativeViewController : UIViewController
@end

@interface ZenoniaNativeSceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic, strong) UIWindow *window;
@end

@implementation ZenoniaNativeSceneDelegate

- (void)scene:(UIScene *)scene
    willConnectToSession:(UISceneSession *)session
             options:(UISceneConnectionOptions *)connectionOptions {
    (void)session;
    (void)connectionOptions;
    UIWindowScene *windowScene = (UIWindowScene *)scene;
    self.window = [[UIWindow alloc] initWithWindowScene:windowScene];
    self.window.rootViewController = [ZenoniaNativeViewController new];
    [self.window makeKeyAndVisible];
}

@end
