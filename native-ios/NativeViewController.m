#import <UIKit/UIKit.h>
#import <AVFoundation/AVFoundation.h>
#include "../native-port/include/zenonia3_native_core.h"

typedef struct z3_native_costume z3_native_costume;

typedef struct {
    bool visible;
    uint16_t pzf_frame;
    uint16_t piece_count;
    uint8_t depth;
} z3_native_costume_layer_frame_t;

typedef struct {
    uint32_t action_row;
    uint32_t frame;
    uint32_t frame_count;
    uint16_t image_index;
    int16_t dx;
    int16_t dy;
    uint8_t hold_byte;
    z3_native_costume_layer_frame_t layers[5];
} z3_native_costume_snapshot_t;

z3_native_costume *z3_native_costume_create(const z3_native_byte *data, size_t len);
void z3_native_costume_destroy(z3_native_costume *player);
bool z3_native_costume_set_part(z3_native_costume *player, uint32_t layer, const z3_native_pzf *resource);
bool z3_native_costume_select_action_row(z3_native_costume *player, uint32_t action_row);
uint32_t z3_native_costume_advance_ticks(z3_native_costume *player, uint32_t ticks);
bool z3_native_costume_snapshot(const z3_native_costume *player, z3_native_costume_snapshot_t *output);
bool z3_native_costume_snapshot_at(const z3_native_costume *player, uint32_t image_index, z3_native_costume_snapshot_t *output);
bool z3_native_player_layer_order(uint8_t head_depth, uint8_t weapon_depth, uint8_t hand_depth, uint8_t *output);
int32_t z3_native_engine_map_grayscale(const z3_native_engine *engine);
size_t z3_native_map_sections_rgba(const z3_native_byte *pzx_data,
                                   size_t pzx_len,
                                   const z3_native_byte *map_data,
                                   size_t map_len,
                                   uint32_t first_section,
                                   uint32_t section_count,
                                   z3_native_byte *output,
                                   size_t output_len,
                                   uint32_t *width,
                                   uint32_t *height);

static const uint32_t Z3BenchmarkUpdateMilliseconds = 35;

@protocol ZenoniaNativeTouchDelegate <NSObject>
- (void)contentTouchesBegan:(NSSet<UITouch *> *)touches;
- (void)contentTouchesMoved:(NSSet<UITouch *> *)touches;
- (void)contentTouchesEnded:(NSSet<UITouch *> *)touches;
- (void)contentTouchesCancelled:(NSSet<UITouch *> *)touches;
@end

@interface ZenoniaNativeContentView : UIView
@property(nonatomic, weak) id<ZenoniaNativeTouchDelegate> touchDelegate;
@end

@implementation ZenoniaNativeContentView

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self != nil) {
        self.multipleTouchEnabled = YES;
    }
    return self;
}

- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [super touchesBegan:touches withEvent:event];
    [self.touchDelegate contentTouchesBegan:touches];
}

- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [super touchesMoved:touches withEvent:event];
    [self.touchDelegate contentTouchesMoved:touches];
}

- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [super touchesEnded:touches withEvent:event];
    [self.touchDelegate contentTouchesEnded:touches];
}

- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [super touchesCancelled:touches withEvent:event];
    [self.touchDelegate contentTouchesCancelled:touches];
}

@end

typedef NS_ENUM(NSInteger, ZenoniaNativeScreen) {
    ZenoniaNativeScreenBootLogo,
    ZenoniaNativeScreenTitle,
    ZenoniaNativeScreenMenu,
    ZenoniaNativeScreenClassSelect,
    ZenoniaNativeScreenIntro,
    ZenoniaNativeScreenGameplay,
};

@interface Z3WorldSource : NSObject
@property(nonatomic, strong) NSData *rgba;
@property(nonatomic) uint32_t width;
@property(nonatomic) uint32_t height;
@end
@implementation Z3WorldSource
@end

@interface Z3WorldPiece : NSObject
@property(nonatomic, strong) Z3WorldSource *source;
@property(nonatomic) CGPoint offset;
@property(nonatomic) uint8_t mode;
@property(nonatomic) uint32_t payload;
@property(nonatomic) BOOL flipX;
@property(nonatomic) BOOL flipY;
@end
@implementation Z3WorldPiece
@end

@interface Z3WorldSprite : NSObject
@property(nonatomic, strong) NSArray<Z3WorldPiece *> *pieces;
@property(nonatomic) CGRect bounds;
@property(nonatomic) CGPoint origin;
@end
@implementation Z3WorldSprite
@end

@interface Z3ActorDraw : NSObject
@property(nonatomic, strong) NSArray<UIImageView *> *views;
@property(nonatomic) CGFloat sortY;
@property(nonatomic) CGFloat sortX;
@property(nonatomic) NSUInteger actorId;
@property(nonatomic) BOOL isPlayer;
@end
@implementation Z3ActorDraw
@end

@interface Z3WorldResource : NSObject
@property(nonatomic, strong) NSData *data;
@property(nonatomic, strong) NSArray<UIImage *> *images;
@property(nonatomic) z3_native_pzf *layout;
@end
@implementation Z3WorldResource
- (void)dealloc { z3_native_pzf_destroy(_layout); }
@end

@interface Z3WorldCanvas : NSObject
@property(nonatomic) z3_native_canvas *canvas;
@property(nonatomic) uint32_t width;
- (instancetype)initWithWidth:(uint32_t)width;
@end
@implementation Z3WorldCanvas
- (instancetype)initWithWidth:(uint32_t)width {
    self = [super init];
    if (self != nil) {
        _width = width;
        _canvas = z3_native_canvas_create(width, 320);
        if (_canvas == NULL) { return nil; }
    }
    return self;
}
- (void)dealloc { z3_native_canvas_destroy(_canvas); }
@end

@interface ZenoniaNativeViewController : UIViewController
- (BOOL)dispatchTitleCondition:(int32_t)kind target:(int32_t)target;
- (void)grantTitleItem:(int16_t)itemID quality:(uint8_t)quality;
@end

@interface ZenoniaNativeViewController () <ZenoniaNativeTouchDelegate>
@property(nonatomic) ZenoniaNativeScreen screen;
@property(nonatomic) CFTimeInterval startedAt;
@property(nonatomic, strong) CADisplayLink *displayLink;
@property(nonatomic, strong) NSTimer *simulationTimer;
@property(nonatomic) NSUInteger simulationMetricCount;
@property(nonatomic) CFTimeInterval simulationMetricStart;
@property(nonatomic) CFTimeInterval simulationMetricWork;
@property(nonatomic) CFTimeInterval simulationMetricLast;
@property(nonatomic) CFTimeInterval simulationMetricMaximumGap;
@property(nonatomic) z3_native_scheduler *simulationScheduler;
@property(nonatomic) BOOL logicalDrawPending;
@property(nonatomic) uint32_t logicalDrawPause;
@property(nonatomic) uint32_t logicalDrawPC;
@property(nonatomic) NSUInteger logicalDrawMap;
@property(nonatomic, strong) ZenoniaNativeContentView *contentView;
@property(nonatomic, weak) UITouch *movementTouch;
@property(nonatomic, weak) UITouch *attackTouch;
@property(nonatomic, strong) UIImageView *backgroundView;
@property(nonatomic, strong) UIImageView *gameMapView;
@property(nonatomic, strong) UIImageView *terrainBackView;
@property(nonatomic, strong) UIImage *terrainBackImage;
@property(nonatomic, strong) Z3WorldCanvas *worldCanvas;
@property(nonatomic, strong) NSMutableArray<NSValue *> *combatHitLines;
@property(nonatomic, strong) NSMutableArray<NSValue *> *pendingCombatEvents;
@property(nonatomic, strong) NSMapTable<UIImage *, Z3WorldSource *> *worldSources;
@property(nonatomic, strong) NSMapTable<UIImageView *, Z3WorldSprite *> *worldViewSprites;
@property(nonatomic, strong) NSMapTable<UIImageView *, NSValue *> *worldViewOrigins;
@property(nonatomic, strong) NSCache<NSString *, Z3WorldSprite *> *worldSprites;
@property(nonatomic, strong) NSCache<NSString *, Z3WorldResource *> *worldResources;
@property(nonatomic, strong) NSMutableSet<NSString *> *worldWarnings;

@property(nonatomic) NSUInteger mapIndex;
@property(nonatomic, strong) UIImageView *bootView;
@property(nonatomic, strong) UIImageView *logoView;
@property(nonatomic, strong) UIImageView *titlePzxView;
@property(nonatomic, strong) UIImageView *menuChromeView;
@property(nonatomic, strong) UIImageView *continueButton;
@property(nonatomic, strong) UIImageView *freshGameView;
@property(nonatomic, strong) UIImageView *pzxContinueView;
@property(nonatomic, strong) UIImageView *pzxNewGameView;
@property(nonatomic, strong) NSArray<UIButton *> *menuButtons;
@property(nonatomic, strong) UIButton *introSkipButton;
@property(nonatomic, strong) UIView *classSelectPanel;
@property(nonatomic, strong) UILabel *classTitleLabel;
@property(nonatomic, strong) NSArray<UIButton *> *classRowButtons;
@property(nonatomic, strong) NSArray<UIView *> *classSwatches;
@property(nonatomic, strong) NSArray<UILabel *> *classNameLabels;
@property(nonatomic, strong) NSArray<UILabel *> *classDescLabels;
@property(nonatomic, strong) UIButton *classConfirmButton;
@property(nonatomic, strong) UIButton *classCancelButton;
@property(nonatomic, strong) UIImageView *optionsPanel;
@property(nonatomic, strong) UISwitch *bgmSwitch;
@property(nonatomic, strong) UISwitch *sfxSwitch;
@property(nonatomic, strong) UISegmentedControl *qualityControl;
@property(nonatomic, strong) UISegmentedControl *speedControl;
@property(nonatomic, strong) UISlider *dpadOpacitySlider;
@property(nonatomic, strong) UILabel *dpadOpacityValueLabel;
@property(nonatomic, strong) NSArray<UILabel *> *optionRowLabels;
@property(nonatomic, strong) UIImageView *infoPanel;
@property(nonatomic, strong) UILabel *infoTitleLabel;
@property(nonatomic, strong) UILabel *infoTextLabel;
@property(nonatomic) NSInteger selectedClass;
@property(nonatomic) NSInteger pendingClass;
@property(nonatomic) BOOL optionBGM;
@property(nonatomic) BOOL optionSFX;
@property(nonatomic) NSInteger optionQuality;
@property(nonatomic) NSInteger optionSpeed;
@property(nonatomic) CGFloat optionDPadOpacity;
@property(nonatomic, strong) UIImageView *introView;
@property(nonatomic, strong) UILabel *touchLabel;
@property(nonatomic, strong) UILabel *copyrightLabel;
@property(nonatomic, strong) UILabel *versionLabel;
@property(nonatomic, strong) UILabel *introLabel;
@property(nonatomic, strong) UIImageView *gameDpadView;
@property(nonatomic, strong) UIImageView *gameAttackView;
@property(nonatomic, strong) UIImageView *gameMenuView;
@property(nonatomic, strong) UIButton *gameSaveButton;
@property(nonatomic, strong) UIView *minimapPlayerView;
@property(nonatomic) CGSize minimapWorldSize;
@property(nonatomic, strong) NSData *minimapNpcTable;
@property(nonatomic, strong) NSMutableDictionary<NSNumber *, UIImageView *> *minimapQuestViews;
@property(nonatomic) CFTimeInterval minimapQuestRefresh;
@property(nonatomic, strong) UIImageView *playerHeadView;
@property(nonatomic, strong) UIImageView *playerArmorView;
@property(nonatomic, strong) UIImageView *playerHandView;
@property(nonatomic, strong) UIImageView *playerWeaponView;
@property(nonatomic, strong) UIImageView *playerEffectView;
@property(nonatomic, strong) NSArray<UIImage *> *playerHeadFrames;
@property(nonatomic, strong) NSArray<UIImage *> *playerArmorFrames;
@property(nonatomic, strong) NSArray<UIImage *> *playerHandFrames;
@property(nonatomic, strong) NSArray<UIImage *> *playerWeaponFrames;
@property(nonatomic, strong) NSArray<UIImage *> *playerEffectFrames;
@property(nonatomic, strong) NSMutableDictionary<NSString *, NSValue *> *playerPzfResources;
@property(nonatomic, strong) NSData *playerPzaData;
@property(nonatomic) z3_native_animation *playerAnimation;
@property(nonatomic) NSUInteger playerPzaFrameCount;
@property(nonatomic) z3_native_costume *playerCostume;
@property(nonatomic, strong) NSArray<NSString *> *playerCostumeAssets;
@property(nonatomic) BOOL playerCostumeSnapshotLogged;
@property(nonatomic, strong) UILabel *gameHudLabel;
@property(nonatomic, strong) UIView *dialoguePanel;
@property(nonatomic, strong) UILabel *dialogueLabel;
@property(nonatomic, strong) UILabel *dialogueNameLabel;
@property(nonatomic, strong) NSArray<NSAttributedString *> *dialogueStyledPages;
@property(nonatomic) uint32_t worldViewportWidth;
@property(nonatomic) NSUInteger weatherMapIndex;
@property(nonatomic) z3_native_particle *weatherParticle;
@property(nonatomic) size_t particlePoolAvailable;
@property(nonatomic, copy) NSString *lastAttackTrace;
@property(nonatomic) uint8_t worldEffectFlags;
@property(nonatomic) int16_t iceOffsetX;
@property(nonatomic) int16_t iceOffsetY;
@property(nonatomic) CGPoint icePreviousCamera;
@property(nonatomic) CGPoint renderedWorldCamera;
@property(nonatomic) BOOL iceCameraInitialized;
@property(nonatomic, strong) NSMutableDictionary<NSNumber *, NSNumber *> *actorShadowFrames;
@property(nonatomic, strong) Z3WorldSprite *dialoguePortrait;
@property(nonatomic) BOOL dialoguePortraitRight;
@property(nonatomic) NSUInteger dialogueTicks;
@property(nonatomic) z3_native_script_player *dialoguePlayer;
@property(nonatomic) z3_native_quests *questSession;
@property(nonatomic) z3_native_titles *titleSession;
@property(nonatomic) z3_native_title_presentation *titlePresentation;
@property(nonatomic, strong) UIImageView *titleRewardView;
@property(nonatomic) BOOL previewTitleShown;

@property(nonatomic) uint32_t dialoguePause;
@property(nonatomic) BOOL scriptSceneActive;
@property(nonatomic) z3_native_screen_effects_t screenEffects;
@property(nonatomic) BOOL worldFrameRendered;
@property(nonatomic) uint16_t pendingMapQuest;
@property(nonatomic) BOOL showingQuestOffer;
@property(nonatomic) BOOL showingQuestCompletion;
@property(nonatomic) uint16_t pendingTurnInQuest;
@property(nonatomic) BOOL previewGroupFinished;
@property(nonatomic) CFTimeInterval previewMovementStarted;
@property(nonatomic) NSInteger previewMovementStage;
@property(nonatomic) BOOL previewMovementFinished;
@property(nonatomic) NSUInteger previewAttackUpdate;
@property(nonatomic) NSUInteger surfaceEffectUpdate;
@property(nonatomic, strong) NSMutableSet<NSNumber *> *flyingActors;
@property(nonatomic, strong) NSMutableDictionary<NSNumber *, AVAudioPlayer *> *nativeSoundPlayers;
@property(nonatomic, strong) NSNumber *nativeMusicID;
@property(nonatomic) BOOL previewQuestAccepted;
@property(nonatomic) BOOL previewNPCTalkStarted;
@property(nonatomic) BOOL previewQuestClaimed;
@property(nonatomic) BOOL previewExitWalkStarted;
@property(nonatomic) BOOL previewReturnHomeReady;
@property(nonatomic) BOOL previewRegretTalkStarted;
@property(nonatomic) BOOL previewRegretClaimed;
@property(nonatomic) NSUInteger previewStoryStopMap;
@property(nonatomic) NSUInteger previewStoryStopPC;
@property(nonatomic) CFTimeInterval previewDialogueNextTap;
@property(nonatomic) uint32_t dialogueMovementActor;
@property(nonatomic) uint32_t dialogueWaitUpdates;
@property(nonatomic, strong) NSArray<NSString *> *dialoguePages;
@property(nonatomic) NSUInteger dialoguePage;
@property(nonatomic) NSUInteger dialogueReveal;
@property(nonatomic, strong) NSData *mapData;
@property(nonatomic, strong) NSData *mapLayoutData;
@property(nonatomic, strong) NSData *scriptData;
@property(nonatomic, strong) NSData *introScriptData;
@property(nonatomic, strong) NSData *dialogueData;
@property(nonatomic, strong) UIImage *mapImage;
@property(nonatomic, strong) UIImage *mapBackImage;
@property(nonatomic, strong) UIImage *mapUpperImage;
@property(nonatomic, strong) NSArray<UIImage *> *logoFrames;
@property(nonatomic, strong) NSArray<UIImage *> *titleFrames;
@property(nonatomic, strong) NSArray<UIImage *> *openingFrames;
@property(nonatomic) NSUInteger nativeStringCount;
@property(nonatomic) NSUInteger introEventCount;
@property(nonatomic) NSUInteger introEventIndex;
@property(nonatomic) CFTimeInterval introEventTime;
@property(nonatomic) CFTimeInterval introElapsed;
@property(nonatomic) NSUInteger playerFacing;
@property(nonatomic) NSUInteger playerEffectFrame;
@property(nonatomic) CFTimeInterval playerEffectTime;
@property(nonatomic) CFTimeInterval lastTickTime;
@property(nonatomic) BOOL frameMetricsEnabled;
@property(nonatomic) NSUInteger frameMetricsCount;
@property(nonatomic) double frameMetricsElapsed;
@property(nonatomic) double frameMetricsWork;
@property(nonatomic) double frameMetricsMaximumGap;
@property(nonatomic) NSUInteger frameMetricsOver25ms;
@property(nonatomic) NSUInteger frameMetricsOver50ms;
@property(nonatomic) NSUInteger frameMetricsOver100ms;
@property(nonatomic) z3_native_game_state *gameState;
@property(nonatomic) z3_native_script_vm *scriptVm;
@property(nonatomic) z3_native_engine *engine;
@property(nonatomic) BOOL engineMapLoaded;
@property(nonatomic, strong) NSMutableArray<UIImageView *> *placementViews;
@property(nonatomic, strong) NSMutableDictionary<NSNumber *, NSValue *> *npcAnimations;
@property(nonatomic, strong) NSMutableArray<NSValue *> *placementAnchors;
@property(nonatomic, strong) NSMutableArray<NSValue *> *placementOffsets;
@property(nonatomic, strong) UIImageView *hudPortraitView;
@property(nonatomic, strong) UIImageView *hudOverlayView;
@property(nonatomic, strong) UIImageView *hudLevelView;
@property(nonatomic) uint32_t hudRenderedLevel;
@property(nonatomic, strong) UIView *hudHpBar;
@property(nonatomic, strong) UIView *hudHpBarBack;
@property(nonatomic, strong) UIView *hudMpBar;
@property(nonatomic, strong) UIView *hudMpBarBack;
@property(nonatomic, strong) UIImageView *quickslotBar;
@property(nonatomic, strong) UIImageView *skillButton;
@property(nonatomic, strong) UIImageView *statsButton;
@property(nonatomic, strong) UIImageView *minimapView;
@property(nonatomic, strong) UIView *minimapPlayerDot;
@property(nonatomic, copy) NSString *gameStartMode;
@property(nonatomic) BOOL restoringEngine;
- (NSString *)nativeStringAtIndex:(NSUInteger)index;
- (NSData *)mapLayoutDataNamed:(NSString *)layoutName;
- (NSString *)tilesetNameForLayout:(NSData *)layout;
- (NSData *)mapTilesDataForLayout:(NSData *)layout;
- (NSString *)backgroundMapLayoutName;
- (void)persistNativeGame;
- (BOOL)restoreNativeGame;
- (BOOL)automationFlag:(NSString *)flag;
- (void)releaseGameplayTouches;
- (void)stopMovement;
- (void)showClassSelect;
- (void)startNewGameWithClass:(NSInteger)classIndex;
- (NSString *)classNameAtIndex:(NSUInteger)index;
@end

static void Z3TitleReward(void *context, uint8_t row, int16_t itemID, uint8_t quality) {
    (void)row;
    [(__bridge ZenoniaNativeViewController *)context grantTitleItem:itemID quality:quality];
}

static bool Z3TitleCondition(void *context, uint8_t kind, int16_t target) {
    return [(__bridge ZenoniaNativeViewController *)context dispatchTitleCondition:kind target:target];
}

@implementation ZenoniaNativeViewController

- (BOOL)prefersStatusBarHidden {
    return YES;
}

- (BOOL)prefersHomeIndicatorAutoHidden {
    return YES;
}

- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    [self setNeedsStatusBarAppearanceUpdate];
}

- (void)viewDidLoad {
    [super viewDidLoad];
    NSInteger previewStopMap = [[NSProcessInfo processInfo].environment[@"ZENONIA_PREVIEW_STOP_MAP"] integerValue];
    self.previewStoryStopMap = previewStopMap > 0 && previewStopMap <= 999 ? (NSUInteger)previewStopMap : 185;
    self.previewStoryStopPC = (NSUInteger)MAX(0, [[[NSProcessInfo processInfo] environment][@"ZENONIA_PREVIEW_STOP_PC"] integerValue]);
    self.view.backgroundColor = UIColor.blackColor;
    self.screen = ZenoniaNativeScreenBootLogo;
    self.startedAt = CACurrentMediaTime();
    self.lastTickTime = self.startedAt;
    self.gameState = z3_native_game_create();
    self.engine = z3_native_engine_create();
    z3_native_engine_seed_gameplay_rng(self.engine, (uint32_t)(int64_t)(CFAbsoluteTimeGetCurrent() * 1000.0));
    NSString *stringPath = [[NSBundle mainBundle] pathForResource:@"StrCODE"
                                                              ofType:@"zt1"
                                                         inDirectory:@"native-assets"];
    NSData *stringData = [NSData dataWithContentsOfFile:stringPath];
    self.nativeStringCount = stringData == nil
        ? 0
        : z3_native_string_count(stringData.bytes, stringData.length);
    NSString *mapPath = [[NSBundle mainBundle] pathForResource:@"XlsMap"
                                                           ofType:@"zt1"
                                                      inDirectory:@"native-assets"];
    self.mapData = [NSData dataWithContentsOfFile:mapPath];
    NSString *mapLayoutPath = [[NSBundle mainBundle] pathForResource:@"map_001"
                                                                 ofType:@"zt1"
                                                            inDirectory:@"native-assets"];
    self.mapLayoutData = [NSData dataWithContentsOfFile:mapLayoutPath];
    NSString *scriptPath = [[NSBundle mainBundle] pathForResource:@"script_map_010_002"
                                                              ofType:@"zt1"
                                                         inDirectory:@"native-assets"];
    NSString *dialoguePath = [[NSBundle mainBundle] pathForResource:@"script_output_dlg"
                                                                ofType:@"dlg"
                                                           inDirectory:@"native-assets"];
    self.scriptData = [NSData dataWithContentsOfFile:scriptPath];
    self.dialogueData = [NSData dataWithContentsOfFile:dialoguePath];
    NSString *introScriptPath = [[NSBundle mainBundle] pathForResource:@"intro_script"
                                                                   ofType:@"zt1"
                                                              inDirectory:@"native-assets"];
    self.introScriptData = [NSData dataWithContentsOfFile:introScriptPath];
    UIImage *logoFrame = [self pzxFrameForAsset:@"logo" frame:1];
    self.logoFrames = logoFrame == nil ? @[] : @[logoFrame];
    self.titleFrames = @[];
    self.openingFrames = [self pzxFramesForAsset:@"opening"];
    self.startedAt = CACurrentMediaTime();
    self.lastTickTime = self.startedAt;

    self.contentView = [ZenoniaNativeContentView new];
    self.contentView.touchDelegate = self;
    self.contentView.backgroundColor = UIColor.blackColor;
    [self.view addSubview:self.contentView];

    self.backgroundView = [UIImageView new];
    self.backgroundView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.backgroundView];

    self.gameMapView = [UIImageView new];
    self.gameMapView.contentMode = UIViewContentModeTopLeft;
    self.gameMapView.clipsToBounds = YES;
    [self.contentView addSubview:self.gameMapView];

    self.terrainBackView = [UIImageView new];
    self.terrainBackView.contentMode = UIViewContentModeTopLeft;
    self.terrainBackView.clipsToBounds = YES;
    [self.contentView insertSubview:self.terrainBackView belowSubview:self.gameMapView];

    self.bootView = [UIImageView new];
    self.bootView.contentMode = UIViewContentModeScaleAspectFit;
    [self.contentView addSubview:self.bootView];

    self.logoView = [UIImageView new];
    self.logoView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.logoView];

    self.titlePzxView = [UIImageView new];
    self.titlePzxView.contentMode = UIViewContentModeScaleToFill;
    self.titlePzxView.alpha = 0.32;
    [self.contentView addSubview:self.titlePzxView];

    self.menuChromeView = [UIImageView new];
    self.menuChromeView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.menuChromeView];

    self.continueButton = [UIImageView new];
    self.continueButton.userInteractionEnabled = YES;
    [self.contentView addSubview:self.continueButton];

    self.freshGameView = [UIImageView new];
    self.freshGameView.userInteractionEnabled = YES;
    [self.contentView addSubview:self.freshGameView];

    self.pzxContinueView = [UIImageView new];
    self.pzxContinueView.contentMode = UIViewContentModeScaleAspectFit;
    [self.contentView addSubview:self.pzxContinueView];

    self.pzxNewGameView = [UIImageView new];
    self.pzxNewGameView.contentMode = UIViewContentModeScaleAspectFit;
    [self.contentView addSubview:self.pzxNewGameView];

    self.introView = [UIImageView new];
    self.introView.contentMode = UIViewContentModeScaleAspectFit;
    [self.contentView addSubview:self.introView];

    self.touchLabel = [UILabel new];
    self.touchLabel.text = @"TOUCH THE SCREEN";
    self.touchLabel.textAlignment = NSTextAlignmentCenter;
    self.touchLabel.textColor = UIColor.whiteColor;
    self.touchLabel.font = [UIFont boldSystemFontOfSize:18.0];
    [self.contentView addSubview:self.touchLabel];

    self.copyrightLabel = [UILabel new];
    self.copyrightLabel.text = @"Copyright © 2011 GAMEVIL, Inc. ALL RIGHTS RESERVED";
    self.copyrightLabel.textAlignment = NSTextAlignmentCenter;
    self.copyrightLabel.textColor = UIColor.whiteColor;
    self.copyrightLabel.font = [UIFont boldSystemFontOfSize:12.0];
    [self.contentView addSubview:self.copyrightLabel];

    self.versionLabel = [UILabel new];
    self.versionLabel.text = @"v1.2.1";
    self.versionLabel.textAlignment = NSTextAlignmentRight;
    self.versionLabel.textColor = UIColor.whiteColor;
    self.versionLabel.font = [UIFont boldSystemFontOfSize:12.0];
    [self.contentView addSubview:self.versionLabel];

    NSInteger envClass = [[NSProcessInfo processInfo].environment[@"ZENONIA_NATIVE_CLASS"] integerValue];
    self.selectedClass = envClass >= 0 && envClass <= 3 ? envClass : 0;
    NSUserDefaults *defaults = [NSUserDefaults standardUserDefaults];
    self.optionBGM = [defaults objectForKey:@"zenonia.native.option.bgm"] == nil ?: [defaults boolForKey:@"zenonia.native.option.bgm"];
    self.optionSFX = [defaults objectForKey:@"zenonia.native.option.sfx"] == nil ?: [defaults boolForKey:@"zenonia.native.option.sfx"];
    self.optionQuality = [defaults objectForKey:@"zenonia.native.option.quality"] == nil ? 3 : [defaults integerForKey:@"zenonia.native.option.quality"];
    self.optionSpeed = [defaults objectForKey:@"zenonia.native.option.speed"] == nil ? 1 : [defaults integerForKey:@"zenonia.native.option.speed"];
    self.optionDPadOpacity = [defaults objectForKey:@"zenonia.native.option.dpad"] == nil ? 1.0 : [defaults doubleForKey:@"zenonia.native.option.dpad"];
    [self buildMenuButtons];
    [self buildClassSelectPanel];
    [self buildOptionsPanel];
    [self buildInfoPanel];
    self.introSkipButton = [UIButton buttonWithType:UIButtonTypeCustom];
    [self.introSkipButton setTitle:@"SKIP" forState:UIControlStateNormal];
    self.introSkipButton.titleLabel.font = [UIFont boldSystemFontOfSize:13.0];
    [self.introSkipButton setTitleColor:UIColor.whiteColor forState:UIControlStateNormal];
    self.introSkipButton.backgroundColor = [UIColor colorWithWhite:0.0 alpha:0.55];
    self.introSkipButton.layer.borderColor = UIColor.whiteColor.CGColor;
    self.introSkipButton.layer.borderWidth = 1.0;
    self.introSkipButton.accessibilityLabel = @"Skip intro";
    [self.introSkipButton addTarget:self action:@selector(skipIntroPressed) forControlEvents:UIControlEventTouchUpInside];
    self.introSkipButton.hidden = YES;
    self.introSkipButton.layer.zPosition = 890.0;
    [self.contentView addSubview:self.introSkipButton];

    self.introLabel = [UILabel new];
    self.introLabel.textAlignment = NSTextAlignmentCenter;
    self.introLabel.textColor = UIColor.whiteColor;
    self.introLabel.font = [UIFont boldSystemFontOfSize:12.0];
    self.introLabel.numberOfLines = 2;
    [self.contentView addSubview:self.introLabel];

    self.gameDpadView = [UIImageView new];
    self.gameDpadView.contentMode = UIViewContentModeScaleToFill;
    self.gameDpadView.alpha = self.optionDPadOpacity;
    [self.contentView addSubview:self.gameDpadView];

    self.gameAttackView = [UIImageView new];
    self.gameAttackView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.gameAttackView];

    self.gameMenuView = [UIImageView new];
    self.gameMenuView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.gameMenuView];
    self.gameSaveButton = [UIButton buttonWithType:UIButtonTypeCustom];
    [self.gameSaveButton setImage:[self asset:@"ui_save"] forState:UIControlStateNormal];
    [self.gameSaveButton setImage:[self asset:@"ui_save_click"] forState:UIControlStateHighlighted];
    self.gameSaveButton.accessibilityLabel = @"Save game";
    [self.gameSaveButton addTarget:self action:@selector(saveGamePressed) forControlEvents:UIControlEventTouchUpInside];
    self.gameSaveButton.layer.zPosition = 815.0;
    [self.contentView addSubview:self.gameSaveButton];
    self.minimapView = [UIImageView new];
    self.minimapView.contentMode = UIViewContentModeScaleAspectFit;
    self.minimapView.backgroundColor = [UIColor colorWithWhite:0.0 alpha:0.65];
    self.minimapView.layer.borderColor = [UIColor colorWithWhite:0.8 alpha:0.8].CGColor;
    self.minimapView.layer.borderWidth = 1.0;
    self.minimapView.layer.magnificationFilter = kCAFilterNearest;
    self.minimapView.layer.zPosition = 815.0;
    [self.contentView addSubview:self.minimapView];
    self.minimapPlayerView = [UIView new];
    self.minimapPlayerView.backgroundColor = UIColor.redColor;
    [self.minimapView addSubview:self.minimapPlayerView];

    self.playerWeaponView = [UIImageView new];
    self.playerWeaponView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.playerWeaponView];

    self.playerArmorView = [UIImageView new];
    self.playerArmorView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.playerArmorView];

    self.playerHandView = [UIImageView new];
    self.playerHandView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.playerHandView];

    self.playerHeadView = [UIImageView new];
    self.playerHeadView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.playerHeadView];

    self.playerEffectView = [UIImageView new];
    self.playerEffectView.contentMode = UIViewContentModeScaleToFill;
    [self.contentView addSubview:self.playerEffectView];
    [self.contentView sendSubviewToBack:self.playerHandView];

    self.gameHudLabel = [UILabel new];
    self.gameHudLabel.textColor = UIColor.whiteColor;
    self.gameHudLabel.font = [UIFont boldSystemFontOfSize:12.0];
    self.gameHudLabel.text = @"HP 100   LV 1";
    [self.contentView addSubview:self.gameHudLabel];
    self.gameHudLabel.layer.zPosition = 800.0;

    self.gameDpadView.layer.zPosition = 800.0;
    self.gameAttackView.layer.zPosition = 800.0;
    self.gameMenuView.layer.zPosition = 800.0;

    self.hudPortraitView = [UIImageView new];
    self.hudPortraitView.layer.magnificationFilter = kCAFilterNearest;
    self.hudPortraitView.layer.zPosition = 810.0;
    [self.contentView addSubview:self.hudPortraitView];

    self.hudOverlayView = [UIImageView new];
    self.hudOverlayView.layer.magnificationFilter = kCAFilterNearest;
    self.hudOverlayView.layer.zPosition = 813.0;
    [self.contentView addSubview:self.hudOverlayView];
    self.hudLevelView = [UIImageView new];
    self.hudLevelView.layer.magnificationFilter = kCAFilterNearest;
    self.hudLevelView.layer.minificationFilter = kCAFilterNearest;
    self.hudLevelView.layer.zPosition = 814.0;
    [self.contentView addSubview:self.hudLevelView];

    self.hudHpBarBack = [UIView new];
    self.hudHpBarBack.backgroundColor = [UIColor colorWithRed:100.0 / 255.0 green:2.0 / 255.0 blue:4.0 / 255.0 alpha:1.0];
    self.hudHpBarBack.layer.zPosition = 811.0;
    self.hudHpBarBack.userInteractionEnabled = NO;
    [self.contentView addSubview:self.hudHpBarBack];

    self.hudHpBar = [UIView new];
    self.hudHpBar.backgroundColor = [UIColor colorWithRed:1.0 green:0.0 blue:0.0 alpha:1.0];
    self.hudHpBar.layer.zPosition = 812.0;
    self.hudHpBar.userInteractionEnabled = NO;
    [self.contentView addSubview:self.hudHpBar];

    self.hudMpBarBack = [UIView new];
    self.hudMpBarBack.backgroundColor = [UIColor colorWithRed:122.0 / 255.0 green:89.0 / 255.0 blue:0.0 alpha:1.0];
    self.hudMpBarBack.layer.zPosition = 811.0;
    self.hudMpBarBack.userInteractionEnabled = NO;
    [self.contentView addSubview:self.hudMpBarBack];

    self.hudMpBar = [UIView new];
    self.hudMpBar.backgroundColor = [UIColor colorWithRed:1.0 green:209.0 / 255.0 blue:8.0 / 255.0 alpha:1.0];
    self.hudMpBar.layer.zPosition = 812.0;
    self.hudMpBar.userInteractionEnabled = NO;
    [self.contentView addSubview:self.hudMpBar];

    self.quickslotBar = [UIImageView new];
    self.quickslotBar.layer.magnificationFilter = kCAFilterNearest;
    self.quickslotBar.layer.zPosition = 800.0;
    [self.contentView addSubview:self.quickslotBar];

    self.skillButton = [UIImageView new];
    self.skillButton.layer.zPosition = 800.0;
    [self.contentView addSubview:self.skillButton];

    self.statsButton = [UIImageView new];
    self.statsButton.layer.zPosition = 800.0;
    [self.contentView addSubview:self.statsButton];


    self.minimapPlayerDot = [UIView new];
    self.minimapPlayerDot.backgroundColor = UIColor.yellowColor;
    self.minimapPlayerDot.layer.cornerRadius = 1.5;
    self.minimapPlayerDot.layer.zPosition = 806.0;
    self.minimapPlayerDot.userInteractionEnabled = NO;
    [self.contentView addSubview:self.minimapPlayerDot];

    self.dialoguePanel = [UIView new];
    self.dialoguePanel.backgroundColor = UIColor.clearColor;
    self.dialoguePanel.layer.borderColor = [UIColor colorWithRed:225.0 / 255.0 green:201.0 / 255.0 blue:165.0 / 255.0 alpha:1.0].CGColor;
    self.dialoguePanel.layer.borderWidth = 0;
    self.dialoguePanel.layer.masksToBounds = YES;
    self.dialoguePanel.userInteractionEnabled = NO;
    [self.contentView addSubview:self.dialoguePanel];
    self.dialoguePanel.layer.zPosition = 900.0;

    self.dialogueLabel = [UILabel new];
    self.dialogueLabel.textColor = UIColor.whiteColor;
    self.dialogueLabel.font = [UIFont systemFontOfSize:10.0];
    self.dialogueLabel.numberOfLines = 0;
    self.dialogueLabel.lineBreakMode = NSLineBreakByWordWrapping;
    self.dialogueLabel.textAlignment = NSTextAlignmentLeft;
    [self.dialoguePanel addSubview:self.dialogueLabel];
    self.dialogueLabel.layer.zPosition = 901.0;
    self.dialogueNameLabel = [UILabel new];
    self.dialogueNameLabel.textColor = [UIColor colorWithRed:225.0 / 255.0 green:201.0 / 255.0 blue:165.0 / 255.0 alpha:1.0];
    self.dialogueNameLabel.font = [UIFont systemFontOfSize:10.0];
    [self.dialoguePanel addSubview:self.dialogueNameLabel];

    UITapGestureRecognizer *tap =
        [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleTap:)];
    tap.cancelsTouchesInView = NO;
    tap.delaysTouchesBegan = NO;
    tap.delaysTouchesEnded = NO;
    [self.contentView addGestureRecognizer:tap];
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(saveBeforeBackground:)
                                                 name:UIApplicationDidEnterBackgroundNotification
                                               object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(resignActive:)
                                                 name:UIApplicationWillResignActiveNotification
                                               object:nil];
    self.displayLink = [CADisplayLink displayLinkWithTarget:self selector:@selector(tick:)];
    self.frameMetricsEnabled = [self automationFlag:@"--frame-metrics"];
    [self.displayLink addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    [self showBootLogo];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(resumeSimulation:)
        name:UIApplicationDidBecomeActiveNotification object:nil];
    [self startSimulationTimer];
}

- (void)dealloc {
    [self.simulationTimer invalidate];
    z3_native_scheduler_destroy(self.simulationScheduler);
    z3_native_particle_destroy(self.weatherParticle);
    for (NSValue *value in self.combatHitLines) { z3_native_hit_line_destroy(value.pointerValue); }
    for (NSValue *value in self.pendingCombatEvents) { z3_native_combat_event_destroy(value.pointerValue); }
    [[NSNotificationCenter defaultCenter] removeObserver:self];
    for (NSValue *value in self.playerPzfResources.allValues) {
        z3_native_pzf_destroy(value.pointerValue);
    }
    for (NSValue *value in self.npcAnimations.allValues) { z3_native_animation_destroy(value.pointerValue); }
    z3_native_quests_destroy(self.questSession);
    z3_native_title_presentation_destroy(self.titlePresentation);
    z3_native_titles_destroy(self.titleSession);
    z3_native_animation_destroy(self.playerAnimation);
    z3_native_costume_destroy(self.playerCostume);
    z3_native_script_vm_destroy(self.scriptVm);
    z3_native_script_player_destroy(self.dialoguePlayer);
    z3_native_game_destroy(self.gameState);
    z3_native_engine_destroy(self.engine);
}

- (UIImage *)asset:(NSString *)name {
    NSString *path = [[NSBundle mainBundle] pathForResource:name
                                                     ofType:@"png"
                                                inDirectory:@"native-assets"];
    return path == nil ? nil : [UIImage imageWithContentsOfFile:path];
}

- (UIImage *)rgbaImageWithData:(NSData *)rgba
                          width:(uint32_t)width
                         height:(uint32_t)height {
    if (rgba.length == 0 || width == 0 || height == 0) {
        return nil;
    }
    CGColorSpaceRef colorSpace = CGColorSpaceCreateDeviceRGB();
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)rgba);
    CGBitmapInfo bitmapInfo = (CGBitmapInfo)kCGImageAlphaLast;
    CGImageRef imageRef = CGImageCreate(width,
                                        height,
                                        8,
                                        32,
                                        width * 4,
                                        colorSpace,
                                        bitmapInfo,
                                        provider,
                                        NULL,
                                        false,
                                        kCGRenderingIntentDefault);
    UIImage *image = imageRef == NULL
        ? nil
        : [UIImage imageWithCGImage:imageRef scale:1.0 orientation:UIImageOrientationUp];
    if (imageRef != NULL) {
        CGImageRelease(imageRef);
    }
    if (provider != NULL) {
        CGDataProviderRelease(provider);
    }
    if (colorSpace != NULL) {
        CGColorSpaceRelease(colorSpace);
    }
    return image;
}

- (UIImage *)pzdImageFromData:(NSData *)data
                         frame:(NSUInteger)frameIndex
                         width:(uint32_t)width
                        height:(uint32_t)height
                   rgbaLength:(size_t)rgbaLength {
    if (rgbaLength == 0 ||
        z3_native_pzd_frame_rgba(data.bytes,
                                 data.length,
                                 (uint32_t)frameIndex,
                                 NULL,
                                 0) != rgbaLength) {
        return nil;
    }
    NSMutableData *rgba = [NSMutableData dataWithLength:rgbaLength];
    if (z3_native_pzd_frame_rgba(data.bytes,
                                 data.length,
                                 (uint32_t)frameIndex,
                                 rgba.mutableBytes,
                                 rgba.length) != rgbaLength) {
        return nil;
    }
    return [self rgbaImageWithData:rgba width:width height:height];
}

- (UIImage *)mapImageFromAssets {
    NSString *foregroundName = [NSString stringWithFormat:@"map_%03lu", (unsigned long)self.mapIndex];
    NSData *foregroundLayout = [self mapLayoutDataNamed:foregroundName];
    if (foregroundLayout == nil) {
        return nil;
    }
    NSData *foregroundTiles = [self mapTilesDataForLayout:foregroundLayout];
    if (foregroundTiles == nil) {
        return nil;
    }

    NSString *backgroundName = [self backgroundMapLayoutName];
    if (backgroundName == nil) {
        uint32_t width = 0;
        uint32_t height = 0;
        size_t rgbaLength = z3_native_map_rgba(foregroundTiles.bytes,
                                                foregroundTiles.length,
                                                foregroundLayout.bytes,
                                                foregroundLayout.length,
                                                NULL,
                                                0,
                                                &width,
                                                &height);
        if (rgbaLength == 0 || width == 0 || height == 0) {
            return nil;
        }
        NSMutableData *rgba = [NSMutableData dataWithLength:rgbaLength];
        if (z3_native_map_rgba(foregroundTiles.bytes,
                               foregroundTiles.length,
                               foregroundLayout.bytes,
                               foregroundLayout.length,
                               rgba.mutableBytes,
                               rgba.length,
                               &width,
                               &height) != rgbaLength) {
            return nil;
        }
        NSLog(@"Z3MAP overlay foreground=%@ foregroundTiles=%@ size=%ux%u",
              foregroundName,
              [self tilesetNameForLayout:foregroundLayout],
              width,
              height);
        return [self rgbaImageWithData:rgba width:width height:height];
    }

    NSData *backgroundLayout = [self mapLayoutDataNamed:backgroundName];
    NSData *backgroundTiles = [self mapTilesDataForLayout:backgroundLayout];
    if (backgroundLayout == nil || backgroundTiles == nil) {
        return nil;
    }

    uint32_t width = 0;
    uint32_t height = 0;
    size_t rgbaLength = z3_native_map_composite_rgba(backgroundTiles.bytes,
                                                      backgroundTiles.length,
                                                      backgroundLayout.bytes,
                                                      backgroundLayout.length,
                                                      foregroundTiles.bytes,
                                                      foregroundTiles.length,
                                                      foregroundLayout.bytes,
                                                      foregroundLayout.length,
                                                      NULL,
                                                      0,
                                                      &width,
                                                      &height);
    if (rgbaLength == 0 || width == 0 || height == 0) {
        return nil;
    }
    NSMutableData *rgba = [NSMutableData dataWithLength:rgbaLength];
    if (z3_native_map_composite_rgba(backgroundTiles.bytes,
                                      backgroundTiles.length,
                                      backgroundLayout.bytes,
                                      backgroundLayout.length,
                                      foregroundTiles.bytes,
                                      foregroundTiles.length,
                                      foregroundLayout.bytes,
                                      foregroundLayout.length,
                                      rgba.mutableBytes,
                                      rgba.length,
                                      &width,
                                      &height) != rgbaLength) {
        return nil;
    }
    NSLog(@"Z3MAP composite foreground=%@ background=%@ foregroundTiles=%@ backgroundTiles=%@ size=%ux%u",
          foregroundName,
          backgroundName,
          [self tilesetNameForLayout:foregroundLayout],
          [self tilesetNameForLayout:backgroundLayout],
          width,
          height);
    return [self rgbaImageWithData:rgba width:width height:height];
}

- (UIImage *)mapSectionImageFromTiles:(NSData *)tiles
                               layout:(NSData *)layout
                                first:(uint32_t)first
                                count:(uint32_t)count {
    if (tiles == nil || layout == nil) { return nil; }
    uint32_t width = 0;
    uint32_t height = 0;
    size_t rgbaLength = z3_native_map_sections_rgba(tiles.bytes,
                                                    tiles.length,
                                                    layout.bytes,
                                                    layout.length,
                                                    first,
                                                    count,
                                                    NULL,
                                                    0,
                                                    &width,
                                                    &height);
    if (rgbaLength == 0 || width == 0 || height == 0) {
        return nil;
    }
    NSMutableData *rgba = [NSMutableData dataWithLength:rgbaLength];
    if (z3_native_map_sections_rgba(tiles.bytes,
                                    tiles.length,
                                    layout.bytes,
                                    layout.length,
                                    first,
                                    count,
                                    rgba.mutableBytes,
                                    rgba.length,
                                    &width,
                                    &height) != rgbaLength) {
        return nil;
    }
    return [self rgbaImageWithData:rgba width:width height:height];
}

- (void)loadTerrainSplitImages {
    NSString *foregroundName = [NSString stringWithFormat:@"map_%03lu", (unsigned long)self.mapIndex];
    NSData *foregroundLayout = [self mapLayoutDataNamed:foregroundName];
    NSData *foregroundTiles = [self mapTilesDataForLayout:foregroundLayout];
    self.mapBackImage = [self mapSectionImageFromTiles:foregroundTiles layout:foregroundLayout first:0 count:2];
    self.mapUpperImage = [self mapSectionImageFromTiles:foregroundTiles layout:foregroundLayout first:2 count:1];
    NSString *backgroundName = [self backgroundMapLayoutName];
    self.terrainBackImage = backgroundName == nil ? nil : [self imageFromMapLayoutNamed:backgroundName];
}

- (NSData *)mapLayoutDataNamed:(NSString *)layoutName {
    NSString *path = [[NSBundle mainBundle] pathForResource:layoutName
                                                      ofType:@"zt1"
                                                 inDirectory:@"native-assets"];
    return path == nil ? nil : [NSData dataWithContentsOfFile:path];
}

- (NSString *)tilesetNameForLayout:(NSData *)layout {
    uint32_t tilesetId = 0;
    if (layout == nil ||
        !z3_native_map_tileset_id(layout.bytes, layout.length, &tilesetId) ||
        tilesetId < 1 ||
        tilesetId > 999) {
        return @"map_001";
    }
    return [NSString stringWithFormat:@"map_%03u", tilesetId];
}

- (NSData *)mapTilesDataForLayout:(NSData *)layout {
    NSString *tilesName = [self tilesetNameForLayout:layout];
    NSString *path = [[NSBundle mainBundle] pathForResource:tilesName
                                                      ofType:@"pzx"
                                                 inDirectory:@"native-assets"];
    return path == nil ? nil : [NSData dataWithContentsOfFile:path];
}

- (NSString *)backgroundMapLayoutName {
    if (self.mapData == nil) {
        return nil;
    }
    uint8_t backgroundId = 0;
    size_t length = z3_native_gxl_field_copy(self.mapData.bytes,
                                             self.mapData.length,
                                             (uint32_t)self.mapIndex,
                                             32,
                                             1,
                                             &backgroundId,
                                             sizeof(backgroundId));
    if (length != 1 || backgroundId == 0 || backgroundId == 255) {
        return nil;
    }
    return [NSString stringWithFormat:@"map_%03u", backgroundId];
}

- (UIImage *)backgroundImageFromAssets {
    if (self.mapData == nil) {
        return nil;
    }
   uint8_t backgroundId = 0;
    size_t length = z3_native_gxl_field_copy(self.mapData.bytes,
                                             self.mapData.length,
                                             (uint32_t)self.mapIndex,
                                             32,
                                             1,
                                             &backgroundId,
                                             sizeof(backgroundId));
    if (length != 1 || backgroundId == 0 || backgroundId == 255) {
        return nil;
    }
    return [self imageFromMapLayoutNamed:[NSString stringWithFormat:@"map_%03u", backgroundId]];
}

- (UIImage *)imageFromMapLayoutNamed:(NSString *)layoutName {
    NSString *layoutPath = [[NSBundle mainBundle] pathForResource:layoutName
                                                              ofType:@"zt1"
                                                         inDirectory:@"native-assets"];
    NSData *layout = layoutPath == nil ? nil : [NSData dataWithContentsOfFile:layoutPath];
    if (layout == nil) {
        return nil;
    }
    NSString *tilesName = @"map_001";
    uint32_t tilesetId = 0;
    if (z3_native_map_tileset_id(layout.bytes, layout.length, &tilesetId) &&
        tilesetId >= 1 && tilesetId <= 999) {
        tilesName = [NSString stringWithFormat:@"map_%03u", tilesetId];
    }
    NSString *tilesPath = [[NSBundle mainBundle] pathForResource:tilesName
                                                              ofType:@"pzx"
                                                         inDirectory:@"native-assets"];
    NSData *tiles = tilesPath == nil ? nil : [NSData dataWithContentsOfFile:tilesPath];
    if (tiles == nil) {
        return nil;
    }
    NSLog(@"Z3MAP layout=%@ tiles=%@ ts=%u", layoutName, tilesName, tilesetId);
    uint32_t width = 0;
    uint32_t height = 0;
    size_t rgbaLength = z3_native_map_rgba(tiles.bytes,
                                           tiles.length,
                                           layout.bytes,
                                           layout.length,
                                           NULL,
                                           0,
                                           &width,
                                           &height);
    if (rgbaLength == 0) {
        return nil;
    }
    NSMutableData *rgba = [NSMutableData dataWithLength:rgbaLength];
    if (z3_native_map_rgba(tiles.bytes,
                           tiles.length,
                           layout.bytes,
                           layout.length,
                           rgba.mutableBytes,
                           rgba.length,
                           &width,
                           &height) != rgbaLength) {
        return nil;
    }
    return [self rgbaImageWithData:rgba width:width height:height];
}

- (NSArray<UIImage *> *)pzdFramesForAsset:(NSString *)name {
    CFTimeInterval started = CACurrentMediaTime();
    NSString *path = [[NSBundle mainBundle] pathForResource:name
                                                     ofType:@"pzd"
                                                inDirectory:@"native-assets"];
    NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
    if (data == nil) {
        return @[];
    }
    z3_native_pzd *resource = z3_native_pzd_create(data.bytes, data.length);
    if (resource == NULL) {
        return @[];
    }
    NSMutableArray<UIImage *> *frames = [NSMutableArray array];
    uint32_t count = z3_native_pzd_count(resource);
    for (uint32_t frameIndex = 0; frameIndex < count; frameIndex++) {
        uint32_t width = 0;
        uint32_t height = 0;
        size_t length = 0;
        const uint8_t *pixels = z3_native_pzd_pixels(resource, frameIndex, &width, &height, &length);
        NSData *rgba = pixels == NULL ? nil : [NSData dataWithBytes:pixels length:length];
        UIImage *image = [self rgbaImageWithData:rgba width:width height:height];
        if (image == nil) {
            [frames removeAllObjects];
            break;
        }
        [frames addObject:image];
    }
    z3_native_pzd_destroy(resource);
    if (self.frameMetricsEnabled) {
        NSLog(@"Z3_SPRITE_LOAD asset=%@ frames=%lu elapsed_ms=%.3f", name,
              (unsigned long)frames.count, (CACurrentMediaTime() - started) * 1000.0);
    }
    return [frames copy];
}

- (UIImage *)pzxImageFromData:(NSData *)data
                         frame:(NSUInteger)frameIndex
                         width:(uint32_t)width
                        height:(uint32_t)height
                   rgbaLength:(size_t)rgbaLength {
    if (rgbaLength == 0 ||
        z3_native_pzx_frame_rgba(data.bytes,
                                 data.length,
                                 (uint32_t)frameIndex,
                                 NULL,
                                 0) != rgbaLength) {
        return nil;
    }
    NSMutableData *rgba = [NSMutableData dataWithLength:rgbaLength];
    if (z3_native_pzx_frame_rgba(data.bytes,
                                 data.length,
                                 (uint32_t)frameIndex,
                                 rgba.mutableBytes,
                                 rgba.length) != rgbaLength) {
        return nil;
    }
    return [self rgbaImageWithData:rgba width:width height:height];
}

- (UIImage *)pzxFrameForAsset:(NSString *)name frame:(NSUInteger)frameIndex {
    NSString *path = [[NSBundle mainBundle] pathForResource:name
                                                     ofType:@"pzx"
                                                inDirectory:@"native-assets"];
    NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
    if (data == nil) {
        return nil;
    }
    uint32_t width = 0;
    uint32_t height = 0;
    if (!z3_native_pzx_frame_info(data.bytes,
                                  data.length,
                                  (uint32_t)frameIndex,
                                  &width,
                                  &height)) {
        return nil;
    }
    size_t rgbaLength = z3_native_pzx_frame_rgba(data.bytes,
                                                 data.length,
                                                 (uint32_t)frameIndex,
                                                 NULL,
                                                 0);
    return [self pzxImageFromData:data
                             frame:frameIndex
                             width:width
                            height:height
                       rgbaLength:rgbaLength];
}

- (NSArray<UIImage *> *)pzxFramesForAsset:(NSString *)name {
    NSString *path = [[NSBundle mainBundle] pathForResource:name
                                                     ofType:@"pzx"
                                                inDirectory:@"native-assets"];
    NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
    if (data == nil) {
        return @[];
    }
    uint32_t frameCount = z3_native_pzx_frame_count(data.bytes, data.length);
    NSMutableArray<UIImage *> *frames = [NSMutableArray arrayWithCapacity:frameCount];
    for (uint32_t frameIndex = 0; frameIndex < frameCount; frameIndex += 1) {
        uint32_t width = 0;
        uint32_t height = 0;
        if (!z3_native_pzx_frame_info(data.bytes,
                                      data.length,
                                      frameIndex,
                                      &width,
                                      &height)) {
            return @[];
        }
        size_t rgbaLength = z3_native_pzx_frame_rgba(data.bytes,
                                                     data.length,
                                                     frameIndex,
                                                     NULL,
                                                     0);
        UIImage *image = [self pzxImageFromData:data
                                          frame:frameIndex
                                          width:width
                                         height:height
                                    rgbaLength:rgbaLength];
        if (image == nil) {
            return @[];
        }
        [frames addObject:image];
    }
    return [frames copy];
}

- (NSString *)nativeStringAtIndex:(NSUInteger)index {
    if (index >= self.nativeStringCount) {
        return nil;
    }
    NSString *path = [[NSBundle mainBundle] pathForResource:@"StrCODE"
                                                     ofType:@"zt1"
                                                inDirectory:@"native-assets"];
    NSData *data = [NSData dataWithContentsOfFile:path];
    if (data == nil) {
        return nil;
    }
    size_t length = z3_native_string_copy(data.bytes, data.length, (uint32_t)index, NULL, 0);
    NSMutableData *output = [NSMutableData dataWithLength:length];
    if (length > 0) {
        z3_native_string_copy(data.bytes, data.length, (uint32_t)index, output.mutableBytes, length);
    }
    return [[NSString alloc] initWithData:output encoding:NSUTF8StringEncoding];
}

- (Z3WorldSprite *)compositeNamed:(NSString *)name frame:(int32_t)frame {
    if (frame < 0) { return nil; }
    [self prepareWorldCaches];
    Z3WorldResource *resource = [self.worldResources objectForKey:name];
    if (resource == nil) {
        resource = [Z3WorldResource new];
        NSString *path = [[NSBundle mainBundle] pathForResource:name ofType:@"pzx" inDirectory:@"native-assets"];
        resource.data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
        resource.layout = z3_native_pzx_layout_create(resource.data.bytes, resource.data.length);
        resource.images = resource.layout == NULL ? @[] : [self pzxFramesForAsset:name];
        [self.worldResources setObject:resource forKey:name];
    }
    uint32_t count = z3_native_pzf_frame_count(resource.layout);
    if (count == 0) { return nil; }
    uint32_t selected = MIN((uint32_t)frame, count - 1);
    NSString *key = [NSString stringWithFormat:@"composite:%@:%u", name, selected];
    Z3WorldSprite *sprite = [self.worldSprites objectForKey:key];
    if (sprite == nil) {
        sprite = [self worldSpriteWithLayout:resource.layout images:resource.images frame:selected];
        [self.worldSprites setObject:sprite forKey:key];
    }
    return sprite;
}

- (BOOL)dispatchTitleCondition:(int32_t)kind target:(int32_t)target {
    BOOL scriptTopPresent = self.scriptSceneActive && self.dialoguePlayer != NULL;
    if (self.titleSession == NULL || (!scriptTopPresent &&
        (kind == 5 || !z3_native_engine_title_rewards_supported(self.engine)))) { return NO; }
    int32_t last = -1;
    return z3_native_titles_dispatch(self.titleSession, kind, target, scriptTopPresent,
        NULL, Z3TitleReward, (__bridge void *)self, &last);
}

- (void)grantTitleItem:(int16_t)itemID quality:(uint8_t)quality {
    z3_native_title_item_grant_t grant = {0};
    uint32_t result = z3_native_engine_grant_title_reward(self.engine, itemID, quality, &grant);
    if (result == Z3_TITLE_GRANT_INSERTED) {
        [self dispatchTitleCondition:1 target:itemID];
        uint16_t ready = 0;
        if (!z3_native_quests_condition_event(self.questSession, 4, (uint16_t)itemID, &ready)) {
            [self worldWarning:@"title acquisition quest condition rejected"];
        }
    } else {
        [self worldWarning:result == Z3_TITLE_GRANT_FULL ? @"title reward inventory full" : @"title reward insertion unsupported"];
    }
    if (![self presentTitleRewardItem:itemID]) { [self worldWarning:@"title reward presentation unavailable"]; }
    NSLog(@"Z3_TITLE_GRANT item=%d quality=%u result=%u slot=%d", itemID, quality, result, grant.slot);
}

- (void)consumeFinalizedCombatConditions {
    for (NSUInteger index = 0; index < self.pendingCombatEvents.count;) {
        z3_native_combat_event *event = self.pendingCombatEvents[index].pointerValue;
        if (z3_native_combat_event_kind(event) != Z3_COMBAT_EVENT_DEATH_FINALIZED) { index++; continue; }
        uint16_t ready = 0;
        uint32_t result = z3_native_quests_consume_combat_event(self.questSession, event,
            Z3TitleCondition, (__bridge void *)self, &ready);
        if (result == 1) {
            z3_native_combat_event_destroy(event);
            [self.pendingCombatEvents removeObjectAtIndex:index];
            NSLog(@"Z3_COMBAT conditions_consumed ready=%u", ready);
        } else { index++; }
    }
}

- (BOOL)presentTitleRewardItem:(int16_t)itemID {
    if (itemID < 724 || itemID > 771) { return NO; }
    NSString *path = [[NSBundle mainBundle] pathForResource:@"XlsItem" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *table = path == nil ? nil : [NSData dataWithContentsOfFile:path];
    uint8_t piece = 0, palette = 0, nameBytes[26] = {0};
    if (z3_native_gxl_field_copy(table.bytes, table.length, itemID, 0, 1, &piece, 1) != 1 ||
        z3_native_gxl_field_copy(table.bytes, table.length, itemID, 1, 1, &palette, 1) != 1 ||
        z3_native_gxl_field_copy(table.bytes, table.length, itemID, 2, sizeof(nameBytes), nameBytes, sizeof(nameBytes)) == 0) { return NO; }
    NSUInteger nameLength = 0;
    while (nameLength < sizeof(nameBytes) && nameBytes[nameLength] != 0) { nameLength++; }
    NSString *name = [[NSString alloc] initWithBytes:nameBytes length:nameLength encoding:NSUTF8StringEncoding];
    UIImage *icon = [self uiSheetFrame:@"dynamic_ItemIconComm" frame:48 + piece palette:palette];
    UIImage *top = [self uiSheetFrame:@"com_Popup" frame:11];
    UIImage *middle = [self uiSheetFrame:@"com_Popup" frame:12];
    UIImage *bottom = [self uiSheetFrame:@"com_Popup" frame:13];
    UIImage *button = [self uiSheetFrame:@"com_Popup" frame:14];
    if (name == nil || icon == nil || top == nil || middle == nil || bottom == nil || button == nil) { return NO; }
    UIGraphicsBeginImageContextWithOptions(CGSizeMake(480, 320), NO, 1);
    [top drawAtPoint:CGPointMake(102, 89)];
    for (NSUInteger row = 0; row < 23; row++) { [middle drawAtPoint:CGPointMake(102, 112 + row * 4)]; }
    [bottom drawAtPoint:CGPointMake(102, 202)];
    [button drawAtPoint:CGPointMake(197, 182)];
    UIFont *font = [UIFont systemFontOfSize:10];
    NSMutableParagraphStyle *center = [NSMutableParagraphStyle new];
    center.alignment = NSTextAlignmentCenter;
    NSRegularExpression *controls = [NSRegularExpression regularExpressionWithPattern:@"!c[0-9A-Fa-f]{6}|!C" options:0 error:nil];
    for (NSUInteger line = 0; line < 2; line++) {
        NSString *text = [self nativeStringAtIndex:30 + line] ?: @"";
        text = [controls stringByReplacingMatchesInString:text options:0 range:NSMakeRange(0, text.length) withTemplate:@""];
        [text drawInRect:line == 0 ? CGRectMake(124, 117, 232, 20) : CGRectMake(126, 137, 228, 20)
            withAttributes:@{NSFontAttributeName:font, NSForegroundColorAttributeName:line == 0 ? UIColor.whiteColor : UIColor.yellowColor,
                             NSParagraphStyleAttributeName:center}];
    }
    NSDictionary *attributes = @{NSFontAttributeName:font, NSForegroundColorAttributeName:UIColor.whiteColor};
    CGFloat nameX = floor((480 - [name sizeWithAttributes:attributes].width) / 2);
    [icon drawAtPoint:CGPointMake(nameX - 10, 155)];
    [name drawAtPoint:CGPointMake(nameX + 10, 157) withAttributes:attributes];
    UIImage *image = UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    if (self.titleRewardView == nil) {
        self.titleRewardView = [UIImageView new];
        self.titleRewardView.layer.magnificationFilter = kCAFilterNearest;
        [self.contentView addSubview:self.titleRewardView];
    }
    self.titleRewardView.image = image;
    self.titleRewardView.frame = self.contentView.bounds;
    self.titleRewardView.hidden = NO;
    [self.contentView bringSubviewToFront:self.titleRewardView];
    [self triggerNativeSound:40 looping:NO];
    if (self.titlePresentation == NULL) { self.titlePresentation = z3_native_title_presentation_create(); }
    z3_native_title_presentation_present(self.titlePresentation);
    [self stopMovement];
    NSLog(@"Z3_TITLE_POPUP item=%d palette=%u lockout=15", itemID, palette);
    return YES;
}

- (void)dismissTitleReward {
    uint32_t flags = z3_native_title_presentation_callback(self.titlePresentation, 0x30000, self.scriptSceneActive ? 1 : 0);
    if ((flags & Z3_TITLE_CALLBACK_ACCEPTED) == 0) { return; }
    self.titleRewardView.hidden = YES;
    [self updateGameplayHUDVisibility];
    NSLog(@"Z3_TITLE_POPUP dismissed flags=%u", flags);
}

- (BOOL)questModalHasChoice {
    return self.showingQuestOffer && z3_native_quests_type(self.questSession, self.pendingMapQuest) > 0;
}

- (void)layoutDialogueAtScale:(CGFloat)scale {
    if (self.showingQuestOffer || self.showingQuestCompletion) {
        self.dialoguePanel.frame = CGRectMake(90 * scale, 70 * scale, 300 * scale, 180 * scale);
        self.dialogueNameLabel.frame = CGRectMake(35 * scale, 7 * scale, 230 * scale, 14 * scale);
        self.dialogueNameLabel.font = [UIFont systemFontOfSize:10 * scale];
        self.dialogueNameLabel.textColor = z3_native_quests_type(self.questSession, self.pendingMapQuest) == 0
            ? [UIColor colorWithRed:1 green:127.0 / 255.0 blue:0 alpha:1] : UIColor.whiteColor;
        self.dialogueLabel.font = [UIFont systemFontOfSize:10 * scale];
        CGFloat height = MIN(123 * scale, [self.dialogueLabel sizeThatFits:CGSizeMake(230 * scale, CGFLOAT_MAX)].height);
        self.dialogueLabel.frame = CGRectMake(35 * scale, 32 * scale, 230 * scale, height);
        return;
    }
    self.dialogueLabel.textColor = UIColor.whiteColor;
    self.dialogueNameLabel.textColor = [UIColor colorWithRed:225.0 / 255.0 green:201.0 / 255.0 blue:165.0 / 255.0 alpha:1.0];
    BOOL left = self.dialoguePortrait != nil && !self.dialoguePortraitRight;
    self.dialoguePanel.frame = CGRectMake(0, 257 * scale, 480 * scale, 63 * scale);
    self.dialoguePanel.layer.borderWidth = 0;
    self.dialogueLabel.frame = CGRectMake((left ? 85 : 10) * scale, 19 * scale,
        (self.dialoguePortrait == nil ? 445 : 380) * scale, 35 * scale);
    self.dialogueLabel.font = [UIFont systemFontOfSize:10 * scale];
    self.dialogueNameLabel.frame = CGRectMake((left ? 89 : 13) * scale, (left ? 4 : 3) * scale, 380 * scale, 14 * scale);
    self.dialogueNameLabel.font = [UIFont systemFontOfSize:10 * scale];
}

- (void)updateDialogueSpeaker {
    self.dialoguePortrait = nil;
    self.dialoguePortraitRight = NO;
    self.dialogueTicks = 0;
    z3_native_dialogue_speaker_t speaker = {0};
    if (z3_native_dialogue_speaker(self.dialoguePlayer, self.engine, &speaker)) {
        int32_t face = -1;
        if (speaker.kind == 1) {
            face = 0;
            self.dialogueNameLabel.text = [self nativeStringAtIndex:159];
        } else if (speaker.kind == 2) {
            int8_t faceByte = -1;
            NSData *table = self.minimapNpcTable;
            if (z3_native_gxl_field_copy(table.bytes, table.length, speaker.table_id, 0, 1, (uint8_t *)&faceByte, 1) == 1) { face = faceByte; }
            uint8_t bytes[24] = {0};
            size_t length = z3_native_gxl_field_copy(table.bytes, table.length, speaker.table_id, 1, sizeof(bytes), bytes, sizeof(bytes));
            size_t end = 0;
            while (end < length && bytes[end] != 0) { end++; }
            self.dialogueNameLabel.text = [[NSString alloc] initWithBytes:bytes length:end encoding:NSUTF8StringEncoding];
        }
        if (face >= 0) {
            self.dialoguePortrait = [self compositeNamed:[NSString stringWithFormat:@"face_%03d", face] frame:speaker.expression];
            self.dialoguePortraitRight = speaker.direction == 3;
        }
    }
    [self layoutDialogueAtScale:CGRectGetWidth(self.contentView.bounds) / 480.0];
}

- (void)blitWorldSprite:(Z3WorldSprite *)sprite at:(CGPoint)origin mirrored:(BOOL)mirrored {
    for (Z3WorldPiece *piece in sprite.pieces) {
        CGFloat x = mirrored ? origin.x - piece.offset.x - piece.source.width : origin.x + piece.offset.x;
        [self blitWorldSource:piece.source at:CGPointMake(x, origin.y + piece.offset.y)
            mode:piece.mode payload:piece.payload flipX:piece.flipX != mirrored flipY:piece.flipY];
    }
}

- (void)prepareWeatherForCurrentMap {
    if (self.weatherMapIndex == self.mapIndex) { return; }
    self.weatherMapIndex = self.mapIndex;
    z3_native_particle_destroy(self.weatherParticle);
    self.weatherParticle = NULL;
    self.particlePoolAvailable = 400;
    uint8_t particleRow = UINT8_MAX;
    z3_native_gxl_field_copy(self.mapData.bytes, self.mapData.length, (uint32_t)self.mapIndex, 40, 1, &particleRow, 1);
    NSString *particleTablePath = [[NSBundle mainBundle] pathForResource:@"XlsParticle" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *particleTable = [NSData dataWithContentsOfFile:particleTablePath];
    uint8_t definition = UINT8_MAX, resource = UINT8_MAX;
    z3_native_gxl_field_copy(particleTable.bytes, particleTable.length, particleRow, 0, 1, &definition, 1);
    z3_native_gxl_field_copy(particleTable.bytes, particleTable.length, particleRow, 1, 1, &resource, 1);
    if (definition == 1 && resource == 8) {
        NSString *path = [[NSBundle mainBundle] pathForResource:@"ptc_001" ofType:@"ptc" inDirectory:@"native-assets"];
        NSData *data = [NSData dataWithContentsOfFile:path];
        self.weatherParticle = z3_native_particle_create(data.bytes, data.length);
    }
    uint8_t flags = 0;
    z3_native_gxl_field_copy(self.mapData.bytes, self.mapData.length, (uint32_t)self.mapIndex, 39, 1, &flags, 1);
    self.worldEffectFlags = flags;
    self.iceOffsetX = 0;
    self.iceOffsetY = 0;
    self.iceCameraInitialized = NO;
}

- (void)advanceIceWeather {
    if (!(self.worldEffectFlags & 8) || !self.iceCameraInitialized) { return; }
    Z3WorldSprite *sprite = [self compositeNamed:@"dynamic_BGIce" frame:0];
    int32_t width = (int32_t)sprite.bounds.size.width;
    if (width <= 0) { return; }
    int16_t x = (int16_t)floor(self.renderedWorldCamera.x);
    int16_t y = (int16_t)floor(self.renderedWorldCamera.y);
    int32_t dy = ((int32_t)(int16_t)self.icePreviousCamera.y - y) >> 1;
    if (dy > 4) { dy = 0; }
    self.iceOffsetX = (int16_t)(self.iceOffsetX + (int16_t)self.icePreviousCamera.x - x);
    self.iceOffsetY = (int16_t)MAX(0, MIN(5, (int16_t)(self.iceOffsetY + dy)));
    if (self.iceOffsetX > 0) { self.iceOffsetX = (int16_t)(self.iceOffsetX - width); }
    else if (self.iceOffsetX < -width) { self.iceOffsetX = (int16_t)(self.iceOffsetX + width); }
    self.icePreviousCamera = CGPointMake(x, y);
}

- (void)renderIceWeather {
    if (!(self.worldEffectFlags & 8)) { return; }
    Z3WorldSprite *sprite = [self compositeNamed:@"dynamic_BGIce" frame:0];
    int32_t width = (int32_t)sprite.bounds.size.width;
    if (width <= 0) { return; }
    int32_t count = self.worldCanvas.width / width + 3;
    CGFloat left = -((CGFloat)self.worldCanvas.width - 480) * 0.5;
    for (int32_t tile = -1; tile < count - 1; tile++) {
        [self blitWorldSprite:sprite at:CGPointMake(left + self.iceOffsetX + tile * width, self.iceOffsetY) mirrored:NO];
    }
}

- (void)advanceWorldWeatherAtCamera:(CGPoint)camera {
    [self prepareWeatherForCurrentMap];
    self.renderedWorldCamera = camera;
    if (!self.iceCameraInitialized) {
        self.icePreviousCamera = CGPointMake(floor(camera.x), floor(camera.y));
        self.iceCameraInitialized = YES;
    }
    [self advanceIceWeather];
    if ((self.worldEffectFlags & 1) && self.weatherParticle != NULL) {
        size_t available = self.particlePoolAvailable;
        if (!z3_native_particle_step(self.weatherParticle, self.engine,
            (int16_t)floor(self.renderedWorldCamera.x), (int16_t)floor(self.renderedWorldCamera.y), &available)) {
            [self worldWarning:@"particle update rejected"];
        }
        self.particlePoolAvailable = available;
    }
}

- (void)renderWeatherParticles {
    if (!(self.worldEffectFlags & 1) || self.weatherParticle == NULL) { return; }
    z3_native_particle_draw_t draws[64];
    size_t count = z3_native_particle_draws(self.weatherParticle,
        (int16_t)floor(self.renderedWorldCamera.x), (int16_t)floor(self.renderedWorldCamera.y), draws, 64);
    for (size_t index = 0; index < count; index++) {
        z3_native_particle_draw_t draw = draws[index];
        [self blitWorldSource:[self worldSourceForImage:[self uiSheetFrame:@"ptc_ptcimg" frame:draw.bitmap]]
            at:CGPointMake(draw.x, draw.y) mode:(uint8_t)draw.mode payload:(uint32_t)draw.strength flipX:NO flipY:NO];
    }
}

- (void)renderPlayerWaterAtCamera:(CGPoint)camera {
    uint8_t attribute = z3_native_engine_player_surface_attribute(self.engine);
    if ((attribute & 0x0a) != 2) { return; }
    z3_native_engine_snapshot_t state = {0};
    if (!z3_native_engine_snapshot(self.engine, &state)) { return; }
    [self renderWaterAt:CGPointMake(state.player_x - camera.x, state.player_y - camera.y)];
}

- (void)renderWaterAt:(CGPoint)origin {
    Z3WorldSprite *sprite = [self compositeNamed:@"com_Shadow" frame:3 + self.surfaceEffectUpdate % 4];
    [self blitWorldSprite:sprite at:origin mirrored:NO];
    [self blitWorldSprite:sprite at:origin mirrored:NO];
}

- (void)renderActorShadow:(int32_t)frame at:(CGPoint)origin height:(uint32_t)height {
    Z3WorldSprite *sprite = [self compositeNamed:@"com_Shadow" frame:frame];
    for (Z3WorldPiece *piece in sprite.pieces) {
        [self blitWorldSource:piece.source at:CGPointMake(origin.x + piece.offset.x, origin.y + piece.offset.y)
            mode:3 payload:height > 0 ? 127 : 255 flipX:piece.flipX flipY:piece.flipY];
    }
}

- (void)resetCombatPresentation {
    self.titleRewardView.hidden = YES;
    self.previewTitleShown = NO;
    for (NSValue *value in self.combatHitLines) { z3_native_hit_line_destroy(value.pointerValue); }
    [self.combatHitLines removeAllObjects];
    for (NSValue *value in self.pendingCombatEvents) { z3_native_combat_event_destroy(value.pointerValue); }
    [self.pendingCombatEvents removeAllObjects];
}

- (void)collectCombatPresentationEvents {
    if (self.combatHitLines == nil) { self.combatHitLines = [NSMutableArray array]; }
    if (self.pendingCombatEvents == nil) { self.pendingCombatEvents = [NSMutableArray array]; }
    z3_native_combat_event *event;
    while ((event = z3_native_engine_pop_combat_event(self.engine)) != NULL) {
        if ([self automationFlag:@"--preview-combat"]) {
            NSLog(@"Z3_COMBAT event=%u support=%u", z3_native_combat_event_kind(event), z3_native_engine_combat_support(self.engine));
            z3_native_combat_damage_t damage = {0};
            if (z3_native_combat_event_damage(event, &damage)) {
                NSLog(@"Z3_COMBAT damage record=%u nominal=%d applied=%d hp_after=%d critical=%u accepted=%u dead=%u",
                    damage.record, damage.nominal_damage, damage.applied_damage, damage.hp_after, damage.critical, damage.receive_accepted, damage.became_dead);
            }
        }
        if (z3_native_combat_event_kind(event) == Z3_COMBAT_EVENT_HIT_FX) {
            size_t count = z3_native_combat_event_hit_line_count(event);
            if ([self automationFlag:@"--preview-combat"]) { NSLog(@"Z3_COMBAT hit_lines=%zu", count); }
            NSMutableArray<NSValue *> *created = [NSMutableArray arrayWithCapacity:count];
            for (size_t index = 0; index < count; index++) {
                z3_native_hit_line *line = z3_native_combat_event_create_hit_line(event, index);
                if (line == NULL) { break; }
                [created addObject:[NSValue valueWithPointer:line]];
            }
            if (created.count == count) {
                [self.combatHitLines addObjectsFromArray:created];
                z3_native_combat_event_destroy(event);
                continue;
            }
            for (NSValue *value in created) { z3_native_hit_line_destroy(value.pointerValue); }
        }
        [self.pendingCombatEvents addObject:[NSValue valueWithPointer:event]];
    }
    [self consumeFinalizedCombatConditions];
}

- (void)advanceCombatHitLines {
    if ([self scriptInputBlocked]) { return; }
    for (NSInteger index = (NSInteger)self.combatHitLines.count - 1; index >= 0; index--) {
        z3_native_hit_line *line = self.combatHitLines[(NSUInteger)index].pointerValue;
        if (!z3_native_hit_line_step(line, 0, 0)) {
            z3_native_hit_line_destroy(line);
            [self.combatHitLines removeObjectAtIndex:(NSUInteger)index];
        }
    }
}

- (void)renderCombatHitLinesAtCamera:(CGPoint)camera {
    int32_t extra = (int32_t)(self.worldCanvas.width - 480) / 2;
    for (NSValue *value in self.combatHitLines) {
        z3_native_hit_line_draw_t lines[5];
        size_t count = z3_native_hit_line_draws(value.pointerValue, (int16_t)floor(camera.x), (int16_t)floor(camera.y), 0, lines, 5);
        if (count > 5) { [self worldWarning:@"hit line thickness exceeds original recipe"]; continue; }
        for (size_t index = 0; index < count; index++) {
            z3_native_hit_line_draw_t line = lines[index];
            if (!z3_native_canvas_ordinary_line(self.worldCanvas.canvas, line.x0 + extra, line.y0, line.x1 + extra, line.y1, line.argb)) {
                [self worldWarning:@"hit line raster rejected"];
            }
        }
    }
}

- (void)renderDialogueChrome {
    if (self.dialoguePause != 1 || self.dialoguePanel.hidden) { return; }
    if (self.showingQuestOffer || self.showingQuestCompletion) {
        [self blitWorldSprite:[self compositeNamed:@"com_Popup" frame:5] at:CGPointMake(102, 47) mirrored:NO];
        for (NSUInteger row = 0; row <= 43; row++) {
            [self blitWorldSprite:[self compositeNamed:@"com_Popup" frame:6] at:CGPointMake(102, 70 + row * 4) mirrored:NO];
        }
        [self blitWorldSprite:[self compositeNamed:@"com_Popup" frame:7] at:CGPointMake(102, 245) mirrored:NO];
        if ([self questModalHasChoice]) {
            [self blitWorldSprite:[self compositeNamed:@"com_Popup" frame:9] at:CGPointMake(142, 225) mirrored:NO];
            [self blitWorldSprite:[self compositeNamed:@"com_Popup" frame:10] at:CGPointMake(257, 225) mirrored:NO];
        } else {
            [self blitWorldSprite:[self compositeNamed:@"com_Popup" frame:8] at:CGPointMake(197, 225) mirrored:NO];
        }
        return;
    }
    static Z3WorldSource *fill;
    static Z3WorldSource *border;
    if (fill == nil) {
        fill = [Z3WorldSource new]; fill.width = 480; fill.height = 64;
        NSMutableData *pixels = [NSMutableData dataWithLength:480 * 64 * 4];
        uint8_t *p = pixels.mutableBytes;
        for (NSUInteger i = 0; i < 480 * 64; i++) { p[i * 4 + 3] = 255; }
        fill.rgba = pixels;
        border = [Z3WorldSource new]; border.width = 480; border.height = 62;
        NSMutableData *edges = [NSMutableData dataWithLength:480 * 62 * 4];
        uint8_t *e = edges.mutableBytes;
        for (NSUInteger y = 0; y < 62; y++) {
            for (NSUInteger x = 0; x < 480; x++) {
                if (((y == 0 || y == 61) && x >= 2 && x <= 477) ||
                    ((x == 0 || x == 479) && y >= 2 && y <= 59) ||
                    ((x == 1 || x == 478) && (y == 1 || y == 60))) {
                    NSUInteger i = (y * 480 + x) * 4;
                    e[i] = 225; e[i + 1] = 201; e[i + 2] = 165; e[i + 3] = 255;
                }
            }
        }
        border.rgba = edges;
    }
    [self blitWorldSource:fill at:CGPointMake(0, 257) mode:1 payload:14 flipX:NO flipY:NO];
    [self blitWorldSprite:[self compositeNamed:@"com_GameUI" frame:31] at:CGPointMake(0, 320) mirrored:NO];
    [self blitWorldSource:border at:CGPointMake(0, 257) mode:0 payload:0 flipX:NO flipY:NO];
    BOOL left = self.dialoguePortrait != nil && !self.dialoguePortraitRight;
    [self blitWorldSprite:[self compositeNamed:@"com_GameUI" frame:left ? 30 : 29] at:CGPointMake(0, 320) mirrored:NO];
    [self blitWorldSprite:self.dialoguePortrait at:CGPointMake(self.dialoguePortraitRight ? 480 : 0, 317) mirrored:self.dialoguePortraitRight];
    if (self.dialoguePage < self.dialoguePages.count && self.dialogueReveal >= self.dialoguePages[self.dialoguePage].length && (self.dialogueTicks & 4)) {
        CGFloat x = (left ? 85 : 10) + (self.dialoguePortrait == nil ? 445 : 380) + 2;
        [self blitWorldSource:[self worldSourceForImage:[self uiSheetFrame:@"com_GameUI" frame:17]] at:CGPointMake(x, 307) mode:0 payload:0 flipX:NO flipY:NO];
    }
}

- (NSString *)nativeMapNameAtIndex:(NSUInteger)index {
    if (self.mapData == nil ||
        index >= z3_native_gxl_record_count(self.mapData.bytes, self.mapData.length)) {
        return nil;
    }
    uint8_t field[30] = {0};
    size_t length = z3_native_gxl_field_copy(self.mapData.bytes,
                                             self.mapData.length,
                                             (uint32_t)index,
                                             0,
                                             sizeof(field),
                                             field,
                                             sizeof(field));
    if (length == 0) {
        return nil;
    }
    size_t textLength = 0;
    while (textLength < length && field[textLength] != 0) {
        textLength += 1;
    }
    return [[NSString alloc] initWithBytes:field
                                    length:textLength
                                  encoding:NSUTF8StringEncoding];
}

- (NSArray<NSString *> *)pagesForDialogue:(NSString *)text {
    NSMutableAttributedString *styled = [NSMutableAttributedString new];
    UIColor *color = UIColor.whiteColor;
    NSUInteger position = 0;
    while (position < text.length) {
        if (position + 8 <= text.length && [[text substringWithRange:NSMakeRange(position, 2)] isEqualToString:@"!c"]) {
            NSString *hex = [text substringWithRange:NSMakeRange(position + 2, 6)];
            unsigned value = 0;
            NSScanner *scanner = [NSScanner scannerWithString:hex];
            if ([scanner scanHexInt:&value] && scanner.isAtEnd) {
                color = [UIColor colorWithRed:((value >> 16) & 255) / 255.0 green:((value >> 8) & 255) / 255.0 blue:(value & 255) / 255.0 alpha:1];
                position += 8;
                continue;
            }
        }
        NSRange character = [text rangeOfComposedCharacterSequenceAtIndex:position];
        [styled appendAttributedString:[[NSAttributedString alloc] initWithString:[text substringWithRange:character]
            attributes:@{NSFontAttributeName: [UIFont systemFontOfSize:10.0], NSForegroundColorAttributeName: color}]];
        position = NSMaxRange(character);
    }
    if (self.showingQuestOffer || self.showingQuestCompletion) {
        self.dialogueStyledPages = @[styled];
        return @[styled.string];
    }
    NSMutableArray<NSString *> *pages = [NSMutableArray array];
    NSMutableArray<NSAttributedString *> *styledPages = [NSMutableArray array];
    while (styled.length > 0) {
        NSTextStorage *storage = [[NSTextStorage alloc] initWithAttributedString:styled];
        NSLayoutManager *layout = [NSLayoutManager new];
        NSTextContainer *container = [[NSTextContainer alloc] initWithSize:CGSizeMake((self.showingQuestOffer || self.showingQuestCompletion) ? 230.0 : (self.dialoguePortrait == nil ? 445.0 : 380.0), CGFLOAT_MAX)];
        container.lineFragmentPadding = 0;
        container.maximumNumberOfLines = 3;
        container.lineBreakMode = NSLineBreakByWordWrapping;
        [layout addTextContainer:container];
        [storage addLayoutManager:layout];
        NSRange glyphs = [layout glyphRangeForTextContainer:container];
        NSRange characters = [layout characterRangeForGlyphRange:glyphs actualGlyphRange:NULL];
        NSUInteger length = MIN(styled.length, NSMaxRange(characters));
        if (length == 0) { break; }
        NSAttributedString *page = [styled attributedSubstringFromRange:NSMakeRange(0, length)];
        [pages addObject:page.string];
        [styledPages addObject:page];
        [styled deleteCharactersInRange:NSMakeRange(0, length)];
    }
    self.dialogueStyledPages = styledPages;
    return pages.count > 0 ? pages : @[@""];
}

- (void)displayDialogueRange:(NSRange)range {
    if (self.dialoguePage < self.dialogueStyledPages.count && NSMaxRange(range) <= self.dialogueStyledPages[self.dialoguePage].length) {
        NSMutableAttributedString *text = [[self.dialogueStyledPages[self.dialoguePage] attributedSubstringFromRange:range] mutableCopy];
        [text addAttribute:NSFontAttributeName value:[UIFont systemFontOfSize:10 * CGRectGetWidth(self.contentView.bounds) / 480.0] range:NSMakeRange(0, text.length)];
        self.dialogueLabel.attributedText = text;
    } else {
        self.dialogueLabel.text = [self.dialoguePages[self.dialoguePage] substringWithRange:range];
    }
}

- (void)updateDialogueReveal {
    if (self.dialoguePause != 1 || self.dialoguePage >= self.dialoguePages.count) {
        return;
    }
    self.dialogueTicks += 1;
    NSString *page = self.dialoguePages[self.dialoguePage];
    self.dialogueReveal = (self.showingQuestOffer || self.showingQuestCompletion) ? page.length : MIN(page.length, self.dialogueReveal + 2);
    NSRange range = [page rangeOfComposedCharacterSequencesForRange:NSMakeRange(0, self.dialogueReveal)];
    [self displayDialogueRange:range];
    if (self.showingQuestOffer || self.showingQuestCompletion) { [self layoutDialogueAtScale:CGRectGetWidth(self.contentView.bounds) / 480.0]; }
}

- (BOOL)scriptInputBlocked {
    return (self.titleRewardView != nil && !self.titleRewardView.hidden) || self.scriptSceneActive || self.showingQuestOffer || self.showingQuestCompletion || self.dialoguePause == 1;
}

- (void)advanceScriptDialogue {
    if (self.dialoguePlayer == NULL) {
        return;
    }
    z3_native_script_event_t event = {0};
    uint8_t questStates[140];
    if (![self automationFlag:@"--demo-dialogue"] && z3_native_quests_states(self.questSession, questStates, sizeof(questStates))) {
        self.dialoguePause = z3_native_script_player_advance_with_engine_quests(self.dialoguePlayer, self.engine, questStates, sizeof(questStates), &event);
    } else {
        self.dialoguePause = z3_native_script_player_advance_with_flags(self.dialoguePlayer, NULL, 0, &event);
    }
    if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] && [self automationFlag:@"--preview-story-map"]) {
        NSLog(@"Z3_SCRIPT map=%lu pc=%u pause=%u actor=%u values=%u,%u,%u,%u", (unsigned long)self.mapIndex,
              z3_native_script_player_program_counter(self.dialoguePlayer), self.dialoguePause, event.actor,
              event.value0, event.value1, event.value2, event.value3);
    }
    [self prepareWeatherForCurrentMap];
    uint8_t worldFlags = self.worldEffectFlags;
    if (z3_native_script_player_take_world_effect_flags(self.dialoguePlayer, &worldFlags)) {
        self.weatherMapIndex = 0;
        [self prepareWeatherForCurrentMap];
        self.worldEffectFlags = worldFlags;
    }
    if (![self automationFlag:@"--demo-dialogue"]) {
        z3_native_engine_apply_actor_script_events(self.engine, self.dialoguePlayer);
        if (self.dialoguePause == 3) { z3_native_engine_finish_script_scene(self.engine); }
    }
    if (self.dialoguePause == 3) { self.scriptSceneActive = NO; }
    self.dialogueMovementActor = self.dialoguePause == 5 ? event.actor : UINT32_MAX;
    self.dialoguePanel.hidden = self.dialoguePause != 1;
    if ([self scriptInputBlocked]) {
        [self releaseGameplayTouches];
    }
    if (self.dialoguePause == 1) {
        size_t length = z3_native_script_player_text_length(self.dialoguePlayer);
        NSMutableData *bytes = [NSMutableData dataWithLength:length];
        z3_native_script_player_text_copy(self.dialoguePlayer, bytes.mutableBytes, length);
        NSString *text = [[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding] ?: @"";
        text = [[text stringByReplacingOccurrencesOfString:@"!N" withString:@"\n"] stringByReplacingOccurrencesOfString:@"!C" withString:@""];
        size_t nameLength = z3_native_script_player_name_copy(self.dialoguePlayer, NULL, 0);
        NSMutableData *name = [NSMutableData dataWithLength:nameLength];
        z3_native_script_player_name_copy(self.dialoguePlayer, name.mutableBytes, nameLength);
        self.dialogueNameLabel.text = [[NSString alloc] initWithData:name encoding:NSUTF8StringEncoding];
        [self updateDialogueSpeaker];
        self.dialoguePages = [self pagesForDialogue:text];
        self.dialoguePage = 0;
        self.dialogueReveal = 0;
        self.dialogueLabel.text = @"";
        [self releaseGameplayTouches];
    } else if (self.dialoguePause == 3 && self.pendingTurnInQuest != 0) {
        [self showPendingQuestCompletion];
    } else if (self.dialoguePause == 3 && self.pendingMapQuest != 0) {
        [self showPendingQuestOffer];
    } else if (self.dialoguePause == 7) {
        uint16_t destination = (uint16_t)event.value0;
        if (destination == 0) { return; }
        NSData *layout = [self mapLayoutDataNamed:[NSString stringWithFormat:@"map_%03u", destination]];
        if (layout.length == 0) { return; }
        NSUInteger previousMap = self.mapIndex;
        UIImage *previousBack = self.terrainBackImage;
        self.mapIndex = destination;
        [self loadMobAnimationsForEngine:self.engine layout:layout];
        UIImage *image = [self mapImageFromAssets];
        if (image == nil || !z3_native_engine_load_script_destination(self.engine, layout.bytes, layout.length, destination, (uint8_t)event.value1, (uint8_t)event.value2, (uint8_t)event.value3)) {
            self.mapIndex = previousMap;
            self.terrainBackImage = previousBack;
            return;
        }
        self.mapImage = image;
        [self loadTerrainSplitImages];
        self.engineMapLoaded = YES;
        self.restoringEngine = YES;
        [self prepareEngineForCurrentMap];
        [self refreshMinimap];
        [self advanceScriptDialogue];
    } else if (self.dialoguePause == 2) {
        self.dialogueWaitUpdates = (int32_t)event.value0 > 0 ? event.value0 : 0;
    }
}

- (void)handleDialogueTap {
    if (self.dialoguePause != 1 || self.dialoguePage >= self.dialoguePages.count) {
        return;
    }
    NSString *page = self.dialoguePages[self.dialoguePage];
    if (self.dialogueReveal < page.length) {
        self.dialogueReveal = page.length;
        [self displayDialogueRange:NSMakeRange(0, page.length)];
    } else if (self.dialoguePage + 1 < self.dialoguePages.count) {
        self.dialoguePage += 1;
        self.dialogueReveal = 0;
        self.dialogueLabel.text = @"";
    } else if (self.showingQuestCompletion) {
        uint16_t completedQuest = self.pendingTurnInQuest;
        uint16_t nextQuest = 0;
        BOOL claimed = z3_native_quests_claim_reward(self.questSession, self.engine, self.pendingTurnInQuest, &nextQuest);
        self.pendingTurnInQuest = 0;
        self.pendingMapQuest = 0;
        self.showingQuestCompletion = NO;
        self.dialoguePause = 3;
        self.dialoguePanel.hidden = YES;
        if (claimed) { self.previewQuestClaimed = YES; }
        if (claimed && completedQuest == 2 && [[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] && [self automationFlag:@"--preview-regret"]) {
            self.previewRegretClaimed = YES;
            size_t length = z3_native_engine_save_size(self.engine);
            NSMutableData *snapshot = [NSMutableData dataWithLength:length];
            if (z3_native_engine_save(self.engine, snapshot.mutableBytes, length) == length) {
                [snapshot writeToFile:[NSTemporaryDirectory() stringByAppendingPathComponent:@"regret-reward-engine.bin"] atomically:YES];
            }
        }
        if (claimed && nextQuest != 0) {
            [self startQuestScript:nextQuest phase:1];
        }
        if (claimed) {
            [self persistNativeGame];
        } else {
            self.pendingTurnInQuest = completedQuest;
            self.pendingMapQuest = completedQuest;
            self.showingQuestCompletion = YES;
            self.dialoguePause = 1;
            self.dialoguePanel.hidden = NO;
            self.dialoguePages = [self pagesForDialogue:@"Rewards could not be delivered. This quest remains ready to turn in."];
            self.dialoguePage = 0;
            self.dialogueReveal = 0;
            self.dialogueLabel.text = @"";
        }
    } else if (self.showingQuestOffer) {
        if (z3_native_quests_respond_to_offer(self.questSession, self.pendingMapQuest, 0) == 1) {
            if (self.pendingMapQuest == 2 && self.previewQuestClaimed) { self.previewReturnHomeReady = YES; }
            self.pendingMapQuest = 0;
            self.showingQuestOffer = NO;
            [self startScriptDialogue];
            if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
                [self automationFlag:@"--preview-accept"]) {
                self.previewQuestAccepted = YES;
                [self persistNativeGame];
            }
        }
    } else {
        [self advanceScriptDialogue];
    }
}

- (NSString *)questText:(uint32_t)field {
    if (field == 3) {
        NSString *codePath = [[NSBundle mainBundle] pathForResource:@"StrCODE" ofType:@"zt1" inDirectory:@"native-assets"];
        NSString *itemPath = [[NSBundle mainBundle] pathForResource:@"XlsItem" ofType:@"zt1" inDirectory:@"native-assets"];
        NSData *code = [NSData dataWithContentsOfFile:codePath];
        NSData *items = [NSData dataWithContentsOfFile:itemPath];
        size_t length = z3_native_quests_format_ordinary_completion(self.questSession, self.engine, self.pendingMapQuest,
            code.bytes, code.length, items.bytes, items.length, NULL, 0);
        NSMutableData *bytes = [NSMutableData dataWithLength:length];
        if (length > 0 && z3_native_quests_format_ordinary_completion(self.questSession, self.engine, self.pendingMapQuest,
            code.bytes, code.length, items.bytes, items.length, bytes.mutableBytes, length) == length) {
            NSString *text = [[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding];
            return [text stringByReplacingOccurrencesOfString:@"!N" withString:@"\n"] ?: @"";
        }
    }
    if (field == 2) {
        NSString *path = [[NSBundle mainBundle] pathForResource:@"StrCODE" ofType:@"zt1" inDirectory:@"native-assets"];
        NSData *code = [NSData dataWithContentsOfFile:path];
        size_t length = z3_native_quests_format_body(self.questSession, self.pendingMapQuest, 0,
            code.bytes, code.length, self.minimapNpcTable.bytes, self.minimapNpcTable.length, NULL, 0, 0, 0, NULL, 0);
        NSMutableData *bytes = [NSMutableData dataWithLength:length];
        if (length > 0 && z3_native_quests_format_body(self.questSession, self.pendingMapQuest, 0,
            code.bytes, code.length, self.minimapNpcTable.bytes, self.minimapNpcTable.length, NULL, 0, 0, 0, bytes.mutableBytes, length) == length) {
            NSString *text = [[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding];
            return [text stringByReplacingOccurrencesOfString:@"!N" withString:@"\n"] ?: @"";
        }
    }
    size_t length = z3_native_quests_text(self.questSession, self.pendingMapQuest, field, NULL, 0);
    NSMutableData *bytes = [NSMutableData dataWithLength:length];
    z3_native_quests_text(self.questSession, self.pendingMapQuest, field, bytes.mutableBytes, length);
    NSString *text = [[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding] ?: @"";
    return [[text stringByReplacingOccurrencesOfString:@"!N" withString:@"\n"] stringByReplacingOccurrencesOfString:@"!C" withString:@""];
}

- (void)showPendingQuestOffer {
    self.dialoguePortrait = nil;
    self.showingQuestOffer = YES;
    [self layoutDialogueAtScale:CGRectGetWidth(self.contentView.bounds) / 480.0];
    self.dialoguePause = 1;
    self.dialoguePanel.hidden = NO;
    self.dialogueNameLabel.text = [self questText:0];
    self.dialoguePages = [self pagesForDialogue:[self questText:2]];
    self.dialoguePage = 0;
    self.dialogueReveal = 0;
    self.dialogueLabel.text = @"";
    [self releaseGameplayTouches];
}

- (void)showPendingQuestCompletion {
    self.pendingMapQuest = self.pendingTurnInQuest;
    self.showingQuestCompletion = YES;
    self.showingQuestOffer = NO;
    self.dialoguePortrait = nil;
    self.dialoguePause = 1;
    self.dialoguePanel.hidden = NO;
    self.dialogueNameLabel.text = [self questText:0];
    self.dialoguePages = [self pagesForDialogue:[self questText:3]];
    self.dialoguePage = 0;
    self.dialogueReveal = 0;
    self.dialogueLabel.text = @"";
    [self layoutDialogueAtScale:CGRectGetWidth(self.contentView.bounds) / 480.0];
    [self releaseGameplayTouches];
}

- (BOOL)startQuestCallScript:(uint16_t)scriptID {
    if ([self scriptInputBlocked] || self.pendingMapQuest != 0 || self.pendingTurnInQuest != 0) { return NO; }
    NSString *name = [NSString stringWithFormat:@"script_call_%03u", scriptID];
    NSString *path = [[NSBundle mainBundle] pathForResource:name ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *script = path == nil ? nil : [NSData dataWithContentsOfFile:path];
    if (script.length == 0) { return NO; }
    z3_native_script_player *player = z3_native_script_player_create(script.bytes, script.length,
        self.dialogueData.bytes, self.dialogueData.length);
    if (player == NULL) { return NO; }
    z3_native_script_player_destroy(self.dialoguePlayer);
    self.dialoguePlayer = player;
    self.scriptSceneActive = YES;
    self.dialoguePause = 0;
    self.dialogueWaitUpdates = 0;
    self.dialogueMovementActor = UINT32_MAX;
    [self releaseGameplayTouches];
    [self advanceScriptDialogue];
    return YES;
}

- (void)processPendingMobQuestAction {
    while (![self scriptInputBlocked] && self.pendingMapQuest == 0 && self.pendingTurnInQuest == 0) {
        uint16_t value = 0;
        uint32_t kind = z3_native_quests_peek_mob_action(self.questSession, &value);
        BOOL handled = NO;
        if (kind == 1) { handled = z3_native_engine_quest_ready_feedback(self.engine); }
        else if (kind == 2) { handled = [self startQuestCallScript:value]; }
        else if (kind == 3) { handled = [self startQuestScript:value phase:3]; }
        if (!handled) { return; }
        uint16_t consumed = 0;
        z3_native_quests_pop_mob_action(self.questSession, &consumed);
    }
}

- (BOOL)startNPCQuestDialogue:(uint16_t)npcID {
    uint16_t questID = 0;
    int32_t phase = z3_native_quests_talk(self.questSession, self.minimapNpcTable.bytes,
                                        self.minimapNpcTable.length, npcID, 2, &questID);
    return [self startQuestScript:questID phase:phase];
}

- (BOOL)startQuestScript:(uint16_t)questID phase:(int32_t)phase {
    if (phase < 1 || phase > 4 || questID == 0) { return NO; }
    NSArray<NSString *> *suffixes = @[@"S", @"M", @"E", @"N"];
    NSString *name = [NSString stringWithFormat:@"script_quest_%03u_%@", questID, suffixes[phase - 1]];
    NSString *path = [[NSBundle mainBundle] pathForResource:name ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *script = path == nil ? nil : [NSData dataWithContentsOfFile:path];
    if (script.length == 0) {
        if (phase != 3 || [self scriptInputBlocked]) { return NO; }
        self.pendingTurnInQuest = questID;
        self.scriptSceneActive = NO;
        [self showPendingQuestCompletion];
        return YES;
    }
    z3_native_script_player *player = z3_native_script_player_create(script.bytes, script.length,
                                                                   self.dialogueData.bytes, self.dialogueData.length);
    if (player == NULL) { return NO; }
    [self releaseGameplayTouches];
    z3_native_script_player_destroy(self.dialoguePlayer);
    self.dialoguePlayer = player;
    self.scriptSceneActive = YES;
    self.dialoguePause = 0;
    self.dialogueWaitUpdates = 0;
    self.dialogueMovementActor = UINT32_MAX;
    self.pendingMapQuest = phase == 1 ? questID : 0;
    self.pendingTurnInQuest = phase == 3 ? questID : 0;
    self.showingQuestCompletion = NO;
    self.showingQuestOffer = NO;
    self.dialoguePanel.hidden = YES;
    [self advanceScriptDialogue];
    return YES;
}

- (void)startScriptDialogue {
    z3_native_script_player_destroy(self.dialoguePlayer);
    self.dialoguePlayer = NULL;
    self.scriptSceneActive = NO;
    self.dialoguePause = 0;
    self.dialoguePanel.hidden = YES;
    NSData *script = [self automationFlag:@"--demo-dialogue"]
        ? self.scriptData
        : [self entryScriptForCurrentMap:[self.gameStartMode isEqualToString:@"NEW GAME"]];
    self.pendingMapQuest = 0;
    self.pendingTurnInQuest = 0;
    self.showingQuestCompletion = NO;
    self.showingQuestOffer = NO;
    if (![self automationFlag:@"--demo-dialogue"]) {
        NSString *path = [[NSBundle mainBundle] pathForResource:@"XlsGameData" ofType:@"zt1" inDirectory:@"native-assets"];
        NSData *table = path == nil ? nil : [NSData dataWithContentsOfFile:path];
        self.pendingMapQuest = z3_native_quests_map_start(self.questSession, table.bytes, table.length, (uint16_t)self.mapIndex);
        if (self.pendingMapQuest != 0) {
            NSString *name = [NSString stringWithFormat:@"script_quest_%03u_S", self.pendingMapQuest];
            NSString *questPath = [[NSBundle mainBundle] pathForResource:name ofType:@"zt1" inDirectory:@"native-assets"];
            script = questPath == nil ? nil : [NSData dataWithContentsOfFile:questPath];
        }
    }
    if (script.length == 0) {
        if (self.pendingMapQuest != 0) { [self showPendingQuestOffer]; }
        return;
    }
    self.dialoguePlayer = z3_native_script_player_create(script.bytes, script.length,
                                                         self.dialogueData.bytes, self.dialogueData.length);
    self.scriptSceneActive = self.dialoguePlayer != NULL;
    if (!self.scriptSceneActive && self.pendingMapQuest != 0) {
        [self showPendingQuestOffer];
        return;
    }
    [self advanceScriptDialogue];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGRect bounds = self.view.bounds;
    CGFloat scale = MIN(CGRectGetWidth(bounds) / 480.0, CGRectGetHeight(bounds) / 320.0);
    CGSize size = CGSizeMake(480.0 * scale, 320.0 * scale);
    self.contentView.frame = CGRectMake(CGRectGetMidX(bounds) - size.width * 0.5,
                                        CGRectGetMidY(bounds) - size.height * 0.5,
                                        size.width,
                                        size.height);
    self.backgroundView.frame = self.contentView.bounds;
    CGSize mapSize = self.mapImage != nil ? self.mapImage.size : CGSizeMake(480.0, 320.0);
    self.gameMapView.frame = CGRectMake(0.0,
                                        0.0,
                                        mapSize.width * scale,
                                        mapSize.height * scale);
    self.bootView.frame = self.contentView.bounds;
    self.logoView.frame = CGRectMake(31.0 * scale, 72.0 * scale, 418.0 * scale, 172.0 * scale);
    self.titlePzxView.frame = CGRectMake(0.0, 0.0, 480.0 * scale, 88.0 * scale);
    self.menuChromeView.frame = CGRectMake(0.0, 115.0 * scale, 480.0 * scale, 131.0 * scale);
    self.continueButton.frame = CGRectMake(168.0 * scale, 207.0 * scale, 82.0 * scale, 61.0 * scale);
    self.freshGameView.frame = CGRectMake(255.0 * scale, 207.0 * scale, 82.0 * scale, 61.0 * scale);
    self.pzxContinueView.frame = CGRectMake(171.0 * scale,
                                            224.0 * scale,
                                            76.0 * scale,
                                            26.0 * scale);
    self.pzxNewGameView.frame = CGRectMake(258.0 * scale,
                                           224.0 * scale,
                                           76.0 * scale,
                                           26.0 * scale);
    self.touchLabel.frame = CGRectMake(80.0 * scale, 252.0 * scale, 320.0 * scale, 28.0 * scale);
    self.copyrightLabel.frame = CGRectMake(26.0 * scale, 286.0 * scale, 370.0 * scale, 22.0 * scale);
    self.versionLabel.frame = CGRectMake(398.0 * scale, 286.0 * scale, 74.0 * scale, 22.0 * scale);
    self.introView.frame = CGRectMake(28.0 * scale,
                                      25.0 * scale,
                                      424.0 * scale,
                                      220.0 * scale);
    self.introLabel.frame = CGRectMake(36.0 * scale,
                                       252.0 * scale,
                                       408.0 * scale,
                                       48.0 * scale);
    self.introSkipButton.frame = CGRectMake(406.0 * scale, 6.0 * scale, 66.0 * scale, 22.0 * scale);
    CGFloat menuX[2] = {140.0, 258.0};
    CGFloat menuY[3] = {118.0, 184.0, 250.0};
    for (NSUInteger index = 0; index < self.menuButtons.count; index++) {
        self.menuButtons[index].frame = CGRectMake(menuX[index % 2] * scale,
                                                   menuY[index / 2] * scale,
                                                   82.0 * scale,
                                                   61.0 * scale);
    }
    self.classSelectPanel.frame = self.contentView.bounds;
    self.classTitleLabel.frame = CGRectMake(40.0 * scale, 16.0 * scale, 400.0 * scale, 24.0 * scale);
    CGFloat classRowY = 48.0;
    for (NSUInteger index = 0; index < self.classRowButtons.count; index++) {
        UIButton *row = self.classRowButtons[index];
        row.frame = CGRectMake(36.0 * scale, classRowY * scale, 408.0 * scale, 50.0 * scale);
        self.classSwatches[index].frame = CGRectMake(7.0 * scale, 7.0 * scale, 36.0 * scale, 36.0 * scale);
        self.classNameLabels[index].frame = CGRectMake(52.0 * scale, 6.0 * scale, 240.0 * scale, 16.0 * scale);
        self.classNameLabels[index].font = [UIFont boldSystemFontOfSize:12.0 * scale];
        self.classDescLabels[index].frame = CGRectMake(52.0 * scale, 24.0 * scale, 348.0 * scale, 24.0 * scale);
        self.classDescLabels[index].font = [UIFont systemFontOfSize:9.0 * scale];
        classRowY += 56.0;
    }
    self.classConfirmButton.frame = CGRectMake(150.0 * scale, 278.0 * scale, 85.0 * scale, 20.0 * scale);
    self.classCancelButton.frame = CGRectMake(245.0 * scale, 278.0 * scale, 85.0 * scale, 20.0 * scale);
    self.optionsPanel.frame = self.contentView.bounds;
    self.infoPanel.frame = self.contentView.bounds;
    CGRect chrome = [self popupChromeRect];
    CGFloat chromeX = chrome.origin.x * scale;
    CGFloat chromeY = chrome.origin.y * scale;
    CGFloat chromeW = chrome.size.width * scale;
    CGFloat chromeH = chrome.size.height * scale;
    for (UIView *panel in @[self.optionsPanel, self.infoPanel]) {
        for (UIView *subview in panel.subviews) {
            if ([subview isKindOfClass:[UIButton class]]) {
                UIButton *button = (UIButton *)subview;
                if (button.currentTitle.length == 0 && button.currentImage != nil) {
                    button.frame = CGRectMake(chromeX + chromeW - 22.0 * scale, chromeY + 6.0 * scale,
                                              18.0 * scale, 18.0 * scale);
                }
            }
        }
    }
    UILabel *optionsTitle = nil;
    for (UIView *subview in self.optionsPanel.subviews) {
        if ([subview isKindOfClass:[UILabel class]] && [(UILabel *)subview textAlignment] == NSTextAlignmentCenter) {
            optionsTitle = (UILabel *)subview;
        }
    }
    optionsTitle.frame = CGRectMake(chromeX, chromeY + 4.0 * scale, chromeW, 20.0 * scale);
    CGFloat inertY = chromeY + 32.0 * scale;
    for (UIView *subview in self.optionsPanel.subviews) {
        if ([subview isKindOfClass:[UIButton class]] && ((UIButton *)subview).currentTitle.length > 0 &&
            ((UIButton *)subview).tag >= 308) {
            subview.frame = CGRectMake(chromeX + 12.0 * scale, inertY, 110.0 * scale, 20.0 * scale);
            inertY += 24.0 * scale;
        }
    }
    CGFloat controlX = chromeX + chromeW - 200.0 * scale;
    CGFloat rowY = chromeY + 34.0 * scale;
    for (NSUInteger index = 0; index < self.optionRowLabels.count; index++) {
        UILabel *label = self.optionRowLabels[index];
        label.frame = CGRectMake(controlX, rowY, 110.0 * scale, 16.0 * scale);
        switch (index) {
            case 0:
                self.bgmSwitch.frame = CGRectMake(controlX + 115.0 * scale, rowY - 5.0 * scale, 49.0 * scale, 27.0 * scale);
                break;
            case 1:
                self.sfxSwitch.frame = CGRectMake(controlX + 115.0 * scale, rowY - 5.0 * scale, 49.0 * scale, 27.0 * scale);
                break;
            case 3:
                self.qualityControl.frame = CGRectMake(controlX, rowY + 18.0 * scale, 190.0 * scale, 24.0 * scale);
                rowY += 24.0 * scale;
                break;
            case 4:
                self.speedControl.frame = CGRectMake(controlX, rowY + 18.0 * scale, 190.0 * scale, 24.0 * scale);
                rowY += 24.0 * scale;
                break;
            case 5:
                self.dpadOpacityValueLabel.frame = CGRectMake(controlX + 150.0 * scale, rowY, 46.0 * scale, 16.0 * scale);
                self.dpadOpacitySlider.frame = CGRectMake(controlX, rowY + 18.0 * scale, 190.0 * scale, 24.0 * scale);
                rowY += 24.0 * scale;
                break;
            default:
                break;
        }
        rowY += 30.0 * scale;
    }
    for (UIView *subview in self.infoPanel.subviews) {
        if (![subview isKindOfClass:[UIButton class]]) { continue; }
        UIButton *button = (UIButton *)subview;
        if (button.currentTitle.length == 0 && button.currentImage != nil) {
            button.frame = CGRectMake((chrome.origin.x + chrome.size.width - 22.0) * scale,
                                      (chrome.origin.y + 6.0) * scale,
                                      18.0 * scale,
                                      18.0 * scale);
        }
    }
    self.infoTitleLabel.frame = CGRectMake(chrome.origin.x * scale, (chrome.origin.y + 6.0) * scale,
                                           chrome.size.width * scale, 20.0 * scale);
    self.infoTextLabel.frame = CGRectMake((chrome.origin.x + 16.0) * scale, (chrome.origin.y + 40.0) * scale,
                                          (chrome.size.width - 32.0) * scale, (chrome.size.height - 56.0) * scale);
    self.gameDpadView.frame = CGRectMake(14.0 * scale, 184.0 * scale, 116.0 * scale, 116.0 * scale);
    self.gameAttackView.frame = CGRectMake(382.0 * scale, 202.0 * scale, 82.0 * scale, 82.0 * scale);
    self.gameMenuView.frame = CGRectMake(448.0 * scale, -3.0 * scale, 32.0 * scale, 31.0 * scale);
    self.gameSaveButton.frame = CGRectMake(207.0 * scale, -3.0 * scale, 32.0 * scale, 32.0 * scale);
    self.minimapView.frame = CGRectMake(2.0 * scale, 29.0 * scale, 44.0 * scale, 44.0 * scale);
    self.minimapView.layer.borderWidth = scale;
    self.gameHudLabel.frame = CGRectMake(16.0 * scale, 12.0 * scale, 180.0 * scale, 22.0 * scale);
    self.titleRewardView.frame = self.contentView.bounds;
    [self layoutDialogueAtScale:scale];
    [self updateGameplayFrame];
}

- (void)updateHUDLevel {
    uint32_t level = z3_native_engine_player_level(self.engine);
    if (level == self.hudRenderedLevel) { return; }
    self.hudRenderedLevel = level;
    self.hudLevelView.image = nil;
    if (level == 0 || level > 99) { return; }
    NSString *path = [[NSBundle mainBundle] pathForResource:@"com_Number" ofType:@"pzx" inDirectory:@"native-assets"];
    NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
    z3_native_pzf *layout = z3_native_pzx_layout_create(data.bytes, data.length);
    if (layout == NULL) { return; }
    NSString *digits = [NSString stringWithFormat:@"%u", level];
    UIGraphicsBeginImageContextWithOptions(CGSizeMake(11, 7), NO, 1.0);
    CGFloat x = 0;
    for (NSUInteger i = 0; i < digits.length; i++) {
        z3_native_pzf_piece_t piece;
        if (!z3_native_pzf_piece(layout, 2, [digits characterAtIndex:i] - '0', &piece)) { continue; }
        UIImage *image = [self uiSheetFrame:@"com_Number" frame:piece.image_index];
        [image drawAtPoint:CGPointMake(x, piece.dy)];
        x += image.size.width;
    }
    self.hudLevelView.image = UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    z3_native_pzf_destroy(layout);
}

- (void)updateGameplayHUDVisibility {
    BOOL hidden = self.screen != ZenoniaNativeScreenGameplay || [self scriptInputBlocked];
    for (UIView *view in @[self.gameDpadView, self.gameAttackView, self.gameMenuView,
                          self.gameSaveButton, self.hudPortraitView, self.hudOverlayView, self.hudLevelView,
                          self.hudHpBar, self.hudHpBarBack, self.hudMpBar, self.hudMpBarBack,
                          self.quickslotBar, self.statsButton]) {
        view.hidden = hidden;
    }
    self.minimapView.hidden = hidden || self.minimapView.image == nil;
    self.minimapPlayerDot.hidden = self.minimapView.hidden;
    self.skillButton.hidden = YES;
    self.gameHudLabel.hidden = YES;
}

- (void)setGameControlsHidden:(BOOL)hidden {
    self.gameMapView.hidden = hidden;
    self.terrainBackView.hidden = hidden;
    if (hidden) {
        for (UIView *view in self.placementViews) { view.hidden = YES; }
    }
    self.playerHeadView.hidden = hidden;
    self.playerArmorView.hidden = hidden;
    self.playerHandView.hidden = hidden;
    self.playerWeaponView.hidden = hidden;
    self.playerEffectView.hidden = hidden;
    self.dialoguePanel.hidden = hidden || self.dialoguePause != 1;
    self.dialogueLabel.hidden = hidden;
    [self updateGameplayHUDVisibility];
}

- (UIImage *)frameAtIndex:(NSUInteger)index inFrames:(NSArray<UIImage *> *)frames {
    return frames.count == 0 ? nil : frames[index % frames.count];
}

- (void)positionSprite:(UIImageView *)sprite
              centerX:(CGFloat)centerX
                 topY:(CGFloat)topY
                 scale:(CGFloat)scale {
    CGSize size = sprite.image.size;
    sprite.frame = CGRectMake((centerX - size.width * 0.5) * scale,
                              topY * scale,
                              size.width * scale,
                              size.height * scale);
}

- (void)prepareWorldCaches {
    if (self.worldSources != nil) { return; }
    self.worldSources = [NSMapTable weakToStrongObjectsMapTable];
    self.worldViewSprites = [NSMapTable weakToStrongObjectsMapTable];
    self.worldViewOrigins = [NSMapTable weakToStrongObjectsMapTable];
    self.worldSprites = [NSCache new];
    self.worldSprites.countLimit = 1024;
    self.worldResources = [NSCache new];
    self.worldResources.countLimit = 64;
    self.worldWarnings = [NSMutableSet set];
}

- (void)worldWarning:(NSString *)message {
    [self prepareWorldCaches];
    if (![self.worldWarnings containsObject:message]) {
        [self.worldWarnings addObject:message];
        NSLog(@"Z3_WORLD %@", message);
    }
}

- (Z3WorldSource *)worldSourceForImage:(UIImage *)image {
    if (image == nil || image.CGImage == NULL) { return nil; }
    [self prepareWorldCaches];
    Z3WorldSource *cached = [self.worldSources objectForKey:image];
    if (cached != nil) { return cached; }
    CGImageRef cgImage = image.CGImage;
    size_t width = CGImageGetWidth(cgImage), height = CGImageGetHeight(cgImage);
    if (width == 0 || height == 0 || width > 16777216 || height > 16777216 / width) { return nil; }
    NSData *rgba = nil;
    CGBitmapInfo info = CGImageGetBitmapInfo(cgImage);
    if (CGImageGetBitsPerComponent(cgImage) == 8 && CGImageGetBitsPerPixel(cgImage) == 32 &&
        CGImageGetBytesPerRow(cgImage) == width * 4 &&
        CGImageGetAlphaInfo(cgImage) == kCGImageAlphaLast &&
        (info & kCGBitmapByteOrderMask) == kCGBitmapByteOrderDefault &&
        CGColorSpaceGetModel(CGImageGetColorSpace(cgImage)) == kCGColorSpaceModelRGB) {
        rgba = CFBridgingRelease(CGDataProviderCopyData(CGImageGetDataProvider(cgImage)));
    }
    if (rgba.length != width * height * 4) {
        NSMutableData *decoded = [NSMutableData dataWithLength:width * height * 4];
        CGColorSpaceRef colorSpace = CGColorSpaceCreateDeviceRGB();
        CGContextRef context = CGBitmapContextCreate(decoded.mutableBytes, width, height, 8, width * 4,
            colorSpace, (CGBitmapInfo)kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(colorSpace);
        if (context == NULL) { return nil; }
        CGContextSetBlendMode(context, kCGBlendModeCopy);
        CGContextSetInterpolationQuality(context, kCGInterpolationNone);
        CGContextDrawImage(context, CGRectMake(0, 0, width, height), cgImage);
        CGContextRelease(context);
        uint8_t *bytes = decoded.mutableBytes;
        for (size_t i = 0; i < decoded.length; i += 4) {
            unsigned alpha = bytes[i + 3];
            if (alpha == 0 || alpha == 255) { continue; }
            for (size_t channel = 0; channel < 3; channel++) {
                bytes[i + channel] = (uint8_t)MIN(255u, (bytes[i + channel] * 255u + alpha / 2) / alpha);
            }
        }
        rgba = decoded;
    }
    Z3WorldSource *source = [Z3WorldSource new];
    source.rgba = rgba;
    source.width = (uint32_t)width;
    source.height = (uint32_t)height;
    [self.worldSources setObject:source forKey:image];
    return source;
}

- (Z3WorldSprite *)worldSpriteWithLayout:(z3_native_pzf *)layout
                                images:(NSArray<UIImage *> *)images
                                 frame:(uint32_t)frame {
    NSMutableArray<Z3WorldPiece *> *pieces = [NSMutableArray array];
    CGRect bounds = CGRectNull;
    uint32_t count = z3_native_pzf_piece_count(layout, frame);
    for (uint32_t index = 0; index < count; index++) {
        z3_native_pzf_piece_t entry;
        if (!z3_native_pzf_piece(layout, frame, index, &entry) || entry.image_index >= images.count) { continue; }
        Z3WorldSource *source = [self worldSourceForImage:images[entry.image_index]];
        if (source == nil) { continue; }
        Z3WorldPiece *piece = [Z3WorldPiece new];
        piece.source = source;
        piece.offset = CGPointMake(entry.dx, entry.dy);
        BOOL haveRasterEffect = NO;
        BOOL supported = YES;
        for (uint32_t effect = 0; effect < entry.effect_count; effect++) {
            uint8_t opcode = 0;
            uint32_t payload = 0;
            bool hasPayload = false;
            if (!z3_native_pzf_effect(layout, frame, index, effect, &opcode, &payload, &hasPayload)) {
                supported = NO;
                continue;
            }
            if (opcode == 3) { piece.flipX = !piece.flipX; }
            else if (opcode == 4) { piece.flipY = !piece.flipY; }
            else if ((opcode >= 101 && opcode <= 116) || opcode == 127) {
                if (haveRasterEffect || !hasPayload) { supported = NO; }
                haveRasterEffect = YES;
                static const uint8_t modes[] = {1, 1, 2, 3, 6, 7, 8, 9, 10, 11, 12, 13, 19, 19, 19, 19};
                piece.mode = opcode == 127 ? 4 : modes[opcode - 101];
                piece.payload = opcode >= 113 && opcode <= 116 ? opcode - 113 : payload;
            } else if (opcode < 117 || opcode > 126) {
                supported = NO;
            }
        }
        if (!supported) {
            [self worldWarning:[NSString stringWithFormat:@"unsupported effect sequence frame=%u piece=%u", frame, index]];
            continue;
        }
        [pieces addObject:piece];
        bounds = CGRectUnion(bounds, CGRectMake(entry.dx, entry.dy, source.width, source.height));
    }
    Z3WorldSprite *sprite = [Z3WorldSprite new];
    sprite.pieces = pieces;
    sprite.bounds = CGRectIsNull(bounds) ? CGRectZero : bounds;
    sprite.origin = sprite.bounds.origin;
    return sprite;
}

- (z3_native_pzf *)cachedPlayerPzfForAsset:(NSString *)asset {
    [self prepareWorldCaches];
    if (self.playerPzfResources == nil) { self.playerPzfResources = [NSMutableDictionary dictionary]; }
    NSValue *cached = self.playerPzfResources[asset];
    if (cached == nil) {
        NSString *path = [[NSBundle mainBundle] pathForResource:asset ofType:@"pzf" inDirectory:@"native-assets"];
        NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
        cached = [NSValue valueWithPointer:z3_native_pzf_create(data.bytes, data.length)];
        self.playerPzfResources[asset] = cached;
    }
    return cached.pointerValue;
}

- (void)updatePlayerLayer:(UIImageView *)layer
                    asset:(NSString *)asset
                   images:(NSArray<UIImage *> *)images
                    frame:(uint32_t)frame
                   origin:(CGPoint)origin
                    scale:(CGFloat)scale {
    z3_native_pzf *layout = [self cachedPlayerPzfForAsset:asset];
    if (layout == NULL) { return; }
    NSString *key = [NSString stringWithFormat:@"pc:%@:%u", asset, frame];
    Z3WorldSprite *sprite = [self.worldSprites objectForKey:key];
    if (sprite == nil) {
        sprite = [self worldSpriteWithLayout:layout images:images frame:frame];
        [self.worldSprites setObject:sprite forKey:key];
    }
    [self.worldViewSprites setObject:sprite forKey:layer];
    [self.worldViewOrigins setObject:[NSValue valueWithCGPoint:origin] forKey:layer];
    layer.image = nil;
    layer.layer.opacity = 0;
    layer.frame = CGRectMake((origin.x + sprite.bounds.origin.x) * scale,
                             (origin.y + sprite.bounds.origin.y) * scale,
                             sprite.bounds.size.width * scale, sprite.bounds.size.height * scale);
}

- (BOOL)blitWorldSource:(Z3WorldSource *)source at:(CGPoint)origin mode:(uint8_t)mode
               payload:(uint32_t)payload flipX:(BOOL)flipX flipY:(BOOL)flipY {
    if (source == nil || !isfinite(origin.x) || !isfinite(origin.y)) { return NO; }
    double x = floor(origin.x + (self.worldCanvas.width - 480) * 0.5), y = floor(origin.y);
    if (x >= self.worldCanvas.width || y >= 320 || x + source.width <= 0 || y + source.height <= 0) { return YES; }
    if (x < INT32_MIN || x > INT32_MAX || y < INT32_MIN || y > INT32_MAX) { return NO; }
    BOOL result = z3_native_canvas_blit(self.worldCanvas.canvas, source.rgba.bytes, source.rgba.length,
        source.width, source.height, (int32_t)x, (int32_t)y, mode, payload, flipX, flipY);
    if (!result) {
        [self worldWarning:[NSString stringWithFormat:@"rejected blit mode=%u payload=%u", mode, payload]];
    }
    return result;
}

- (NSArray<Z3ActorDraw *> *)sortActorDraws:(NSArray<Z3ActorDraw *> *)actors {
    return [actors sortedArrayWithOptions:NSSortStable usingComparator:^NSComparisonResult(Z3ActorDraw *a, Z3ActorDraw *b) {
        if (a.sortY != b.sortY) { return a.sortY < b.sortY ? NSOrderedAscending : NSOrderedDescending; }
        if (a.sortX != b.sortX) { return a.sortX < b.sortX ? NSOrderedAscending : NSOrderedDescending; }
        return a.actorId < b.actorId ? NSOrderedAscending : a.actorId > b.actorId ? NSOrderedDescending : NSOrderedSame;
    }];
}

- (NSArray<Z3ActorDraw *> *)objectActorDrawsSorted {
    NSMutableArray<Z3ActorDraw *> *actors = [NSMutableArray array];
    for (NSUInteger i = 0; i < self.placementViews.count; i++) {
        UIImageView *view = self.placementViews[i];
        if (view.tag != 0 || view.hidden || [self.worldViewSprites objectForKey:view] == nil) { continue; }
        CGPoint anchor = [self.placementAnchors[i] CGPointValue];
        Z3ActorDraw *actor = [Z3ActorDraw new];
        actor.views = @[view];
        actor.sortY = anchor.y;
        actor.sortX = anchor.x;
        actor.actorId = i;
        [actors addObject:actor];
    }
    return [self sortActorDraws:actors];
}

- (NSArray<Z3ActorDraw *> *)characterActorDrawsSorted {
    NSMutableArray<Z3ActorDraw *> *actors = [NSMutableArray array];
    for (NSUInteger i = 0; i < self.placementViews.count; i++) {
        UIImageView *view = self.placementViews[i];
        if (view.tag == 0 || view.hidden || [self.worldViewSprites objectForKey:view] == nil) { continue; }
        CGPoint anchor = [self.placementAnchors[i] CGPointValue];
        z3_native_npc_snapshot_t actorSnapshot = {0};
        if (z3_native_engine_actor_snapshot(self.engine, (uint32_t)view.tag, &actorSnapshot)) {
            anchor = CGPointMake(actorSnapshot.x, actorSnapshot.y);
        }
        Z3ActorDraw *actor = [Z3ActorDraw new];
        actor.views = @[view];
        actor.sortY = anchor.y;
        actor.sortX = anchor.x;
        actor.actorId = (NSUInteger)view.tag;
        [actors addObject:actor];
    }
    NSMutableArray<UIImageView *> *playerLayers = [NSMutableArray array];
    for (UIImageView *view in @[self.playerHeadView, self.playerArmorView, self.playerWeaponView, self.playerHandView, self.playerEffectView]) {
        if (!view.hidden && [self.worldViewSprites objectForKey:view] != nil) { [playerLayers addObject:view]; }
    }
    if (playerLayers.count > 0) {
        z3_native_engine_snapshot_t state = {0};
        if (z3_native_engine_snapshot(self.engine, &state)) {
            [playerLayers sortUsingComparator:^NSComparisonResult(UIImageView *a, UIImageView *b) {
                CGFloat az = a.layer.zPosition, bz = b.layer.zPosition;
                return az < bz ? NSOrderedAscending : az > bz ? NSOrderedDescending : NSOrderedSame;
            }];
            Z3ActorDraw *player = [Z3ActorDraw new];
            player.views = playerLayers;
            player.sortY = state.player_y;
            player.sortX = state.player_x;
            player.actorId = 0;
            player.isPlayer = YES;
            [actors addObject:player];
        }
    }
    return [self sortActorDraws:actors];
}

- (void)drawActorPass:(NSArray<Z3ActorDraw *> *)actors camera:(CGPoint)camera {
    for (Z3ActorDraw *actor in actors) {
        if (actor.isPlayer) {
            z3_native_engine_snapshot_t state = {0};
            if (z3_native_engine_snapshot(self.engine, &state)) {
                [self renderActorShadow:0 at:CGPointMake(state.player_x - camera.x, state.player_y - camera.y) height:0];
            }
        }
        UIImageView *lastPlayerLayer = actor.isPlayer ? actor.views.lastObject : nil;
        for (UIImageView *view in actor.views) {
            if (!actor.isPlayer && view.tag > 0) {
                NSNumber *frame = self.actorShadowFrames[@(view.tag)];
                z3_native_npc_snapshot_t actorSnapshot = {0};
                if (frame != nil && frame.intValue >= 0 && z3_native_engine_actor_snapshot(self.engine, (uint32_t)view.tag, &actorSnapshot)) {
                    z3_native_mob_combat_state_t combat = {0};
                    int32_t height = z3_native_engine_mob_combat_state(self.engine, (uint32_t)view.tag, &combat) ? combat.reaction_height : actorSnapshot.height;
                    [self renderActorShadow:frame.intValue at:CGPointMake(actorSnapshot.x - camera.x, actorSnapshot.y - camera.y) height:height];
                }
            }
            Z3WorldSprite *sprite = [self.worldViewSprites objectForKey:view];
            CGPoint origin = [[self.worldViewOrigins objectForKey:view] CGPointValue];
            for (Z3WorldPiece *piece in sprite.pieces) {
                [self blitWorldSource:piece.source at:CGPointMake(origin.x + piece.offset.x, origin.y + piece.offset.y)
                                mode:piece.mode payload:piece.payload flipX:piece.flipX flipY:piece.flipY];
            }
            if (view == lastPlayerLayer) { [self renderPlayerWaterAtCamera:camera]; }
            if (!actor.isPlayer && view.tag > 0 && ![self.flyingActors containsObject:@(view.tag)] &&
                (z3_native_engine_actor_surface_attribute(self.engine, (uint32_t)view.tag) & 0x0a) == 2) {
                z3_native_npc_snapshot_t actorSnapshot = {0};
                if (z3_native_engine_actor_snapshot(self.engine, (uint32_t)view.tag, &actorSnapshot)) {
                    z3_native_mob_combat_state_t combat = {0};
                    int32_t height = z3_native_engine_mob_combat_state(self.engine, (uint32_t)view.tag, &combat) ? combat.reaction_height : actorSnapshot.height;
                    if (height <= 0) { [self renderWaterAt:CGPointMake(actorSnapshot.x - camera.x, actorSnapshot.y - camera.y)]; }
                }
            }
        }
    }
}

- (void)composeWorldAtCamera:(CGPoint)camera scale:(CGFloat)scale inspection:(BOOL)inspection {
    if (self.screen != ZenoniaNativeScreenGameplay) {
        self.gameMapView.hidden = YES;
        self.terrainBackView.hidden = YES;
        return;
    }
    if (!isfinite(scale) || scale <= 0) { return; }
    if (self.worldCanvas == nil || self.worldCanvas.width != self.worldViewportWidth) {
        self.worldCanvas = [[Z3WorldCanvas alloc] initWithWidth:self.worldViewportWidth];
    }
    if (self.worldCanvas == nil) {
        [self worldWarning:@"canvas allocation failed"];
        return;
    }
    z3_native_canvas_clear(self.worldCanvas.canvas, 0);
    int32_t mapGrayscale = z3_native_engine_map_grayscale(self.engine);
    uint8_t terrainMode = mapGrayscale >= 0 ? 10 : 0;
    uint32_t terrainPayload = mapGrayscale >= 0 ? (uint32_t)mapGrayscale : 0;
    if (!inspection) {
        CGPoint origin = CGPointMake(-camera.x, -camera.y);
        if (self.terrainBackImage != nil) {
            [self blitWorldSource:[self worldSourceForImage:self.terrainBackImage] at:origin mode:0 payload:0 flipX:NO flipY:NO];
        }
        UIImage *backImage = self.mapBackImage ?: self.mapImage;
        [self blitWorldSource:[self worldSourceForImage:backImage] at:origin mode:terrainMode payload:terrainPayload flipX:NO flipY:NO];
    }
    [self drawActorPass:[self objectActorDrawsSorted] camera:camera];
    if (!inspection) {
        CGPoint origin = CGPointMake(-camera.x, -camera.y);
        [self blitWorldSource:[self worldSourceForImage:self.mapUpperImage] at:origin mode:terrainMode payload:terrainPayload flipX:NO flipY:NO];
    }
    [self drawActorPass:[self characterActorDrawsSorted] camera:camera];
    [self prepareWeatherForCurrentMap];
    self.renderedWorldCamera = camera;
    if (!self.iceCameraInitialized) {
        self.icePreviousCamera = CGPointMake(floor(camera.x), floor(camera.y));
        self.iceCameraInitialized = YES;
    }
    [self renderCombatHitLinesAtCamera:camera];
    [self renderWeatherParticles];
    [self renderIceWeather];
    z3_native_screen_effects_t effects = self.screenEffects;
    if (!z3_native_canvas_screen_effects(self.worldCanvas.canvas, &effects)) {
        [self worldWarning:@"screen blend rejected"];
        return;
    }
    [self renderDialogueChrome];
    NSMutableData *rgba = [NSMutableData dataWithLength:self.worldCanvas.width * 320 * 4];
    if (z3_native_canvas_rgba(self.worldCanvas.canvas, rgba.mutableBytes, rgba.length) != rgba.length) {
        [self worldWarning:@"canvas export failed"];
        return;
    }
    UIImage *image = [self rgbaImageWithData:rgba width:self.worldCanvas.width height:320];
    if (image == nil) { return; }
    self.gameMapView.image = image;
    self.gameMapView.frame = CGRectMake(-((CGFloat)self.worldCanvas.width - 480.0) * 0.5 * scale, 0, self.worldCanvas.width * scale, 320 * scale);
    self.gameMapView.contentMode = UIViewContentModeScaleToFill;
    self.gameMapView.layer.magnificationFilter = kCAFilterNearest;
    self.gameMapView.layer.minificationFilter = kCAFilterNearest;
    self.gameMapView.hidden = self.screen != ZenoniaNativeScreenGameplay;
    self.terrainBackView.layer.opacity = 0;
    self.worldFrameRendered = YES;
}

- (void)latchScreenEffects {
    z3_native_screen_effects_t effects = {0};
    if (z3_native_engine_screen_effects(self.engine, &effects)) {
        self.screenEffects = effects;
    }
}

- (CGPoint)gameplayCamera {
    z3_native_game_snapshot_t snapshot = {0};
    z3_native_game_snapshot(self.gameState, &snapshot);
    CGFloat scale = CGRectGetWidth(self.contentView.bounds) / 480.0;
    self.worldViewportWidth = isfinite(scale) && scale > 0
        ? MAX(480, (uint32_t)floor(CGRectGetWidth(self.view.bounds) / scale / 2) * 2) : 480;
    CGSize mapPixels = self.mapImage != nil ? self.mapImage.size : CGSizeMake(480.0, 320.0);
    CGFloat cameraX = 0.0;
    CGFloat cameraY = 0.0;
    float cameraTargetX = snapshot.player_x;
    float cameraTargetY = snapshot.player_y;
    if (self.engine != NULL) { z3_native_engine_camera_position(self.engine, &cameraTargetX, &cameraTargetY); }
    CGFloat extra = (self.worldViewportWidth - 480) * 0.5;
    if (mapPixels.width > self.worldViewportWidth) {
        cameraX = MAX(extra, MIN(cameraTargetX - 240.0, mapPixels.width - 480.0 - extra));
    } else {
        cameraX = (mapPixels.width - 480.0) * 0.5;
    }
    if (mapPixels.height > 320.0) {
        cameraY = MAX(0.0, MIN(cameraTargetY - 160.0, mapPixels.height - 320.0));
    }
    return CGPointMake(cameraX, cameraY);
}

- (void)updateGameplayFrame {
    self.worldFrameRendered = NO;
    [self updateGameplayHUDVisibility];
    if (self.screen != ZenoniaNativeScreenGameplay) {
        self.gameMapView.hidden = YES;
        self.terrainBackView.hidden = YES;
        for (UIView *view in self.placementViews) { view.hidden = YES; }
        for (UIView *view in @[self.playerHeadView, self.playerArmorView, self.playerHandView, self.playerWeaponView, self.playerEffectView]) {
            view.hidden = YES;
        }
        return;
    }
    if (self.gameState == NULL) {
        return;
    }
    z3_native_game_snapshot_t snapshot;
    if (!z3_native_game_snapshot(self.gameState, &snapshot)) {
        return;
    }
    z3_native_engine_snapshot_t engineSnapshot;
    BOOL haveEngine = self.engine != NULL &&
        z3_native_engine_snapshot(self.engine, &engineSnapshot);
    if (haveEngine && self.engineMapLoaded) {
        snapshot.player_x = engineSnapshot.player_x;
        snapshot.player_y = engineSnapshot.player_y;
        snapshot.attack_active = engineSnapshot.attack_timer_ms != 0;
    }
    z3_native_pza_entry_t entry = {0};
    if (haveEngine) {
        switch (engineSnapshot.direction) {
            case 0: self.playerFacing = 1; break;
            case 2: self.playerFacing = 0; break;
            case 4: self.playerFacing = 3; break;
            case 6: self.playerFacing = 2; break;
            default: break;
        }
    }
    z3_native_player_attack_state_t attack = {0};
    BOOL haveAttack = z3_native_engine_player_attack_state(self.engine, &attack);
    if (haveAttack && [[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] && [self automationFlag:@"--frame-metrics"]) {
        NSString *trace = [NSString stringWithFormat:@"commit=%llu action=%u frame=%u/%u combo=%u active=%u armed=%u pending=%u world=%.3f,%.3f direction=%u motion=%u",
            (unsigned long long)attack.commit_id, attack.pza_action, attack.frame, attack.frame_count,
            attack.combo, attack.basic_active, attack.contact_armed, attack.pending,
            snapshot.player_x, snapshot.player_y, haveEngine ? engineSnapshot.direction : 0,
            haveEngine ? engineSnapshot.motion : 0];
        if (![trace isEqualToString:self.lastAttackTrace]) {
            self.lastAttackTrace = trace;
            NSLog(@"Z3_ATTACK %@", trace);
        }
    }
    if (haveAttack) { snapshot.attack_active = attack.basic_active != 0; }
    uint32_t action = snapshot.attack_active ? 2 : (haveEngine && engineSnapshot.motion == 1 ? 1 : 0);
    BOOL haveEntry;
    if (haveAttack && attack.basic_active) {
        haveEntry = z3_native_animation_entry_at(self.playerAnimation, attack.pza_action, attack.frame, &entry);
    } else {
        z3_native_animation_select_playback(self.playerAnimation, action * 4 + (uint32_t)self.playerFacing, !snapshot.attack_active);
        haveEntry = z3_native_animation_entry(self.playerAnimation, &entry);
    }
    CGFloat scale = CGRectGetWidth(self.contentView.bounds) / 480.0;
    if (scale <= 0) { return; }
    self.worldViewportWidth = MAX(480, (uint32_t)floor(CGRectGetWidth(self.view.bounds) / scale / 2) * 2);
    CGSize mapPixels = self.mapImage != nil ? self.mapImage.size : CGSizeMake(480.0, 320.0);
    if (self.minimapView.image != nil && self.minimapWorldSize.width > 0.0 && self.minimapWorldSize.height > 0.0) {
        CGFloat miniScale = MIN(CGRectGetWidth(self.minimapView.bounds) / self.minimapWorldSize.width,
                               CGRectGetHeight(self.minimapView.bounds) / self.minimapWorldSize.height);
        CGFloat x = (CGRectGetWidth(self.minimapView.bounds) - self.minimapWorldSize.width * miniScale) * 0.5;
        CGFloat y = (CGRectGetHeight(self.minimapView.bounds) - self.minimapWorldSize.height * miniScale) * 0.5;
        self.minimapPlayerView.frame = CGRectMake(x + snapshot.player_x * miniScale - scale,
                                                  y + snapshot.player_y * miniScale - scale,
                                                  2.0 * scale, 2.0 * scale);
    }
    if (!self.minimapView.hidden && CACurrentMediaTime() >= self.minimapQuestRefresh) {
        self.minimapQuestRefresh = CACurrentMediaTime() + 0.1;
        for (UIView *view in self.minimapQuestViews.allValues) { view.hidden = YES; }
        CGFloat cellScale = MIN(CGRectGetWidth(self.minimapView.bounds) / (self.minimapWorldSize.width / 16.0),
                                CGRectGetHeight(self.minimapView.bounds) / (self.minimapWorldSize.height / 16.0));
        CGFloat originX = (CGRectGetWidth(self.minimapView.bounds) - self.minimapWorldSize.width / 16.0 * cellScale) * 0.5;
        CGFloat originY = (CGRectGetHeight(self.minimapView.bounds) - self.minimapWorldSize.height / 16.0 * cellScale) * 0.5;
        for (uint32_t selector = 1; selector <= z3_native_engine_npc_count(self.engine); selector++) {
            int32_t index = z3_native_quests_actor_minimap_image(self.questSession, self.engine, selector,
                self.minimapNpcTable.bytes, self.minimapNpcTable.length, 2);
            z3_native_npc_snapshot_t npc = {0};
            if (index < 0 || !z3_native_engine_npc_snapshot(self.engine, selector, &npc)) { continue; }
            UIImage *image = [self uiSheetFrame:@"com_GameUI" frame:(uint32_t)index];
            if (image == nil) { continue; }
            UIImageView *view = self.minimapQuestViews[@(selector)];
            if (view == nil) {
                view = [UIImageView new];
                view.layer.magnificationFilter = kCAFilterNearest;
                view.userInteractionEnabled = NO;
                self.minimapQuestViews[@(selector)] = view;
                [self.minimapView addSubview:view];
            }
            view.image = image;
            view.hidden = NO;
            view.frame = CGRectMake(originX + (floor(npc.x / 16.0) - floor(image.size.width / 2.0)) * cellScale,
                                    originY + (floor(npc.y / 16.0) - image.size.height) * cellScale,
                                    image.size.width * cellScale, image.size.height * cellScale);
        }
    }
    CGPoint camera = [self gameplayCamera];
    CGFloat cameraX = camera.x, cameraY = camera.y;
   self.gameMapView.frame = CGRectMake(-cameraX * scale,
                                       -cameraY * scale,
                                       mapPixels.width * scale,
                                       mapPixels.height * scale);
    self.terrainBackView.frame = self.gameMapView.frame;
    CGPoint playerOrigin = CGPointMake(snapshot.player_x - cameraX + entry.dx,
                                        snapshot.player_y - cameraY + entry.dy);
    uint32_t pzfFrame = haveEntry ? entry.image_index : UINT32_MAX;
    z3_native_costume_snapshot_t costume;
    BOOL haveCostume = self.playerCostume != NULL && pzfFrame != UINT32_MAX &&
        z3_native_costume_snapshot_at(self.playerCostume, pzfFrame, &costume);
    if (haveCostume && !self.playerCostumeSnapshotLogged) {
        self.playerCostumeSnapshotLogged = YES;
        NSLog(@"Z3_COSTUME snapshot frame=%u layers=%d%d%d%d%d depths=%u%u%u%u%u",
              pzfFrame,
              costume.layers[0].visible, costume.layers[1].visible, costume.layers[2].visible,
              costume.layers[3].visible, costume.layers[4].visible,
              costume.layers[0].depth, costume.layers[1].depth, costume.layers[2].depth,
              costume.layers[3].depth, costume.layers[4].depth);
    }
    NSArray<UIImageView *> *playerLayerViews = @[self.playerHeadView, self.playerArmorView, self.playerWeaponView, self.playerHandView, self.playerEffectView];
    NSArray<NSArray<UIImage *> *> *playerLayerImages = @[self.playerHeadFrames ?: @[], self.playerArmorFrames ?: @[], self.playerWeaponFrames ?: @[], self.playerHandFrames ?: @[], self.playerEffectFrames ?: @[]];
    NSArray<NSString *> *layerAssets = self.playerCostumeAssets ?: @[@"pc_head_0_000", @"pc_armor_0_000", @"pc_weapon_0_000", @"pc_side_hand_0_000", @"pc_effect_0_000"];
    for (uint32_t layer = 0; layer < 5; layer++) {
        UIImageView *layerView = playerLayerViews[layer];
        if (haveCostume && !costume.layers[layer].visible) {
            [self.worldViewSprites removeObjectForKey:layerView];
            [self.worldViewOrigins removeObjectForKey:layerView];
            layerView.hidden = YES;
            continue;
        }
        [self updatePlayerLayer:layerView asset:layerAssets[layer] images:playerLayerImages[layer] frame:pzfFrame origin:playerOrigin scale:scale];
    }
    BOOL playerHidden = self.screen != ZenoniaNativeScreenGameplay ||
        (haveEngine && !z3_native_engine_player_visible(self.engine));
    for (uint32_t layer = 0; layer < 5; layer++) {
        playerLayerViews[layer].hidden = playerHidden || (haveCostume && !costume.layers[layer].visible);
    }
    for (NSUInteger i = 0; i < self.placementViews.count; i++) {
        UIImageView *view = self.placementViews[i];
        CGPoint anchor = [self.placementAnchors[i] CGPointValue];
        CGPoint offset = [self.placementOffsets[i] CGPointValue];
        if (view.tag > 0) {
            z3_native_npc_snapshot_t npc = {0};
            if (!z3_native_engine_actor_snapshot(self.engine, (uint32_t)view.tag, &npc) || npc.visible == 0) {
                view.hidden = YES;
                continue;
            }
            NSString *name = [NSString stringWithFormat:@"char_%03u", npc.sprite_id];
            z3_native_animation *animation = self.npcAnimations[@(view.tag)].pointerValue;
            BOOL walking = z3_native_engine_actor_is_walking(self.engine, (uint32_t)view.tag);
            uint32_t action = (walking ? 4 : 0) + npc.direction;
            z3_native_pza_entry_t animationEntry;
            z3_native_mob_combat_state_t combat = {0};
            BOOL hasCombat = z3_native_engine_mob_combat_state(self.engine, (uint32_t)view.tag, &combat);
            if (hasCombat && combat.death_phase == 5) { view.hidden = YES; continue; }
            BOOL animated;
            if (hasCombat && combat.action >= 2) {
                action = combat.action * 4 + npc.direction;
                animated = z3_native_animation_entry_at(animation, action, combat.frame, &animationEntry);
            } else {
                animated = z3_native_animation_select(animation, action) && z3_native_animation_entry(animation, &animationEntry);
            }
            Z3WorldSprite *sprite = [self placementSpriteNamed:name variant:action animationEntry:animated ? &animationEntry : NULL];
            if (sprite == nil) { view.hidden = YES; continue; }
            [self.worldViewSprites setObject:sprite forKey:view];
            offset = sprite.origin;
            offset.y -= hasCombat ? combat.reaction_height : npc.height;
            anchor = CGPointMake(npc.x, npc.y);
        }
        Z3WorldSprite *sprite = [self.worldViewSprites objectForKey:view];
        CGSize size = sprite.bounds.size;
        if (size.width <= 0.0 || size.height <= 0.0) {
            view.hidden = YES;
            continue;
        }
        view.hidden = NO;
        CGPoint worldOrigin = CGPointMake(anchor.x - cameraX + offset.x - sprite.bounds.origin.x,
                                           anchor.y - cameraY + offset.y - sprite.bounds.origin.y);
        [self.worldViewOrigins setObject:[NSValue valueWithCGPoint:worldOrigin] forKey:view];
        view.frame = CGRectMake((anchor.x - cameraX + offset.x) * scale,
                                (anchor.y - cameraY + offset.y) * scale,
                                size.width * scale,
                                size.height * scale);
        view.layer.zPosition = (CGFloat)anchor.y;
    }
    BOOL inspectSprite = [self automationFlag:@"--sprite-inspection"];
    self.gameMapView.hidden = inspectSprite;
    self.terrainBackView.hidden = inspectSprite;
    if (inspectSprite) {
        for (UIImageView *view in self.placementViews) {
            view.hidden = YES;
        }
    }
    uint8_t layerOrder[5] = {1, 0, 2, 3, 4};
    if (haveCostume) {
        z3_native_player_layer_order(costume.layers[0].depth, costume.layers[2].depth, costume.layers[3].depth, layerOrder);
    }
    for (uint32_t layer = 0; layer < 5; layer++) {
        playerLayerViews[layer].layer.zPosition = (CGFloat)(snapshot.player_y + (layerOrder[layer] + 1) * 0.1);
    }

    [self composeWorldAtCamera:CGPointMake(cameraX, cameraY) scale:scale inspection:inspectSprite];

    self.hudPortraitView.frame = CGRectMake(0.0, -scale, 480.0 * scale, 38.0 * scale);
    self.hudPortraitView.contentMode = UIViewContentModeScaleToFill;
    self.hudOverlayView.frame = CGRectMake(0.0, 0.0, 480.0 * scale, 38.0 * scale);
    [self updateHUDLevel];
    self.hudLevelView.frame = CGRectMake(42.0 * scale, 12.0 * scale, 11.0 * scale, 7.0 * scale);
    self.hudHpBarBack.frame = CGRectMake(94.0 * scale, 3.0 * scale, 105.0 * scale, 4.0 * scale);
    z3_native_player_resources_t resources = {0};
    BOOL known = z3_native_engine_resources(self.engine, &resources);
    CGFloat hpWidth = known && resources.max_hp > 0 ? floor(104.0 * resources.hp / resources.max_hp) : 0;
    CGFloat spWidth = known && resources.max_sp > 0 ? floor(102.0 * resources.sp / resources.max_sp) : 0;
    self.hudHpBar.frame = CGRectMake(95.0 * scale, 2.0 * scale, hpWidth * scale, 5.0 * scale);
    self.hudMpBarBack.frame = CGRectMake(89.0 * scale, 11.0 * scale, 102.0 * scale, 2.0 * scale);
    self.hudMpBar.frame = CGRectMake(89.0 * scale, 10.0 * scale, spWidth * scale, 3.0 * scale);

    self.quickslotBar.frame = CGRectMake(0.0, 0.0, 480.0 * scale, 320.0 * scale);

    CGFloat sideX = 480.0 * scale - 46.0 * scale;
    self.skillButton.frame = CGRectMake(sideX, 60.0 * scale, 38.0 * scale, 38.0 * scale);
    self.statsButton.frame = CGRectMake(sideX, 181.0 * scale, 38.0 * scale, 38.0 * scale);
}

- (void)persistNativeGame {
    if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
        ([self automationFlag:@"--preview-attack-sequence"] || [self automationFlag:@"--preview-quest-missing-end"] || [self automationFlag:@"--preview-title-reward"] || [self automationFlag:@"--preview-combat"] || [self automationFlag:@"--preview-movement"] || [self automationFlag:@"--preview-npc-talk"] || [self automationFlag:@"--preview-exit-walk"] || [self automationFlag:@"--preview-return-home"] || [self automationFlag:@"--preview-regret"] || [self automationFlag:@"--preview-story-map"] || [self automationFlag:@"--preview-first-quest"])) { return; }
    if (self.gameState == NULL || [self scriptInputBlocked] || self.pendingMapQuest != 0) {
        return;
    }
    [self releaseGameplayTouches];
    size_t length = z3_native_game_save_size();
    NSMutableData *data = [NSMutableData dataWithLength:length];
    z3_native_game_save(self.gameState, data.mutableBytes, data.length);
    [[NSUserDefaults standardUserDefaults] setObject:data forKey:@"zenonia.native.save"];
    if (self.engine != NULL && self.engineMapLoaded) {
        size_t engineLength = z3_native_engine_save_size(self.engine);
        NSMutableData *engineData = [NSMutableData dataWithLength:engineLength];
        if (z3_native_engine_save(self.engine, engineData.mutableBytes, engineData.length) == engineLength) {
            NSMutableDictionary *record = [@{@"version": @1, @"map": @(self.mapIndex), @"engine": engineData} mutableCopy];
            size_t questLength = z3_native_quests_save(self.questSession, NULL, 0);
            if (questLength > 0) {
                NSMutableData *quests = [NSMutableData dataWithLength:questLength];
                z3_native_quests_save(self.questSession, quests.mutableBytes, quests.length);
                record[@"quests"] = quests;
            }
            if (self.titleSession != NULL) {
                NSMutableData *states = [NSMutableData dataWithLength:48 * sizeof(int32_t)];
                NSMutableData *counts = [NSMutableData dataWithLength:48 * sizeof(uint16_t)];
                if (!z3_native_titles_records(self.titleSession, states.mutableBytes, counts.mutableBytes, 48)) { return; }
                record[@"titles"] = @{@"version": @1, @"states": states, @"counts": counts};
            }
            [[NSUserDefaults standardUserDefaults] setObject:record forKey:@"zenonia.native.engine.save"];
            z3_native_engine_seed_gameplay_rng(self.engine, (uint32_t)(int64_t)(CFAbsoluteTimeGetCurrent() * 1000.0));
        }
    }
}

- (void)saveGamePressed {
    if (self.screen != ZenoniaNativeScreenGameplay || [self scriptInputBlocked]) {
        return;
    }
    [self persistNativeGame];
}

- (z3_native_titles *)createTitleSessionWithStates:(NSData *)states counts:(NSData *)counts {
    if (states.length != 48 * sizeof(int32_t) || counts.length != 48 * sizeof(uint16_t)) { return NULL; }
    NSString *path = [[NSBundle mainBundle] pathForResource:@"XlsTitle" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *table = [NSData dataWithContentsOfFile:path];
    return z3_native_titles_create(table.bytes, table.length, states.bytes, counts.bytes, 48);
}

- (z3_native_quests *)createQuestSession {
    NSMutableArray<NSData *> *tables = [NSMutableArray array];
    for (NSString *name in @[@"XlsQUEST", @"StrQuestSum", @"StrQuestDetail", @"StrQuestComplete"]) {
        NSString *path = [[NSBundle mainBundle] pathForResource:name ofType:@"zt1" inDirectory:@"native-assets"];
        NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
        if (data.length == 0) { return NULL; }
        [tables addObject:data];
    }
    return z3_native_quests_create(tables[0].bytes, tables[0].length, tables[1].bytes, tables[1].length,
                                   tables[2].bytes, tables[2].length, tables[3].bytes, tables[3].length);
}

- (BOOL)restoreNativeGame {
    id stored = [[NSUserDefaults standardUserDefaults] objectForKey:@"zenonia.native.engine.save"];
    if (stored != nil) {
        if (![stored isKindOfClass:NSDictionary.class] ||
            ![stored[@"version"] isEqual:@1] ||
            ![stored[@"map"] isKindOfClass:NSNumber.class] ||
            ![stored[@"engine"] isKindOfClass:NSData.class]) {
            return NO;
        }
        NSUInteger map = [stored[@"map"] unsignedIntegerValue];
        if (map < 1 || map > 999) {
            return NO;
        }
        NSData *layout = [self mapLayoutDataNamed:[NSString stringWithFormat:@"map_%03lu", (unsigned long)map]];
        NSData *engineData = stored[@"engine"];
        z3_native_engine *restored = z3_native_engine_create();
        NSString *itemPath = [[NSBundle mainBundle] pathForResource:@"XlsItem" ofType:@"zt1" inDirectory:@"native-assets"];
        NSData *itemTable = itemPath == nil ? nil : [NSData dataWithContentsOfFile:itemPath];
        z3_native_engine_load_item_table(restored, itemTable.bytes, itemTable.length);
        [self loadPlayerStatTables:restored];
        [self loadMobAnimationsForEngine:restored layout:layout];
        BOOL valid = layout != nil &&
            z3_native_engine_load_map(restored, layout.bytes, layout.length, (z3_native_u32)map) &&
            z3_native_engine_load(restored, engineData.bytes, engineData.length);
        z3_native_engine_snapshot_t snapshot;
        valid = valid && z3_native_engine_snapshot(restored, &snapshot) &&
            snapshot.screen == 3 && snapshot.has_map != 0 && snapshot.map_id == map;
        z3_native_quests *quests = NULL;
        if (valid && stored[@"quests"] != nil) {
            NSData *questData = [stored[@"quests"] isKindOfClass:NSData.class] ? stored[@"quests"] : nil;
            quests = [self createQuestSession];
            valid = questData != nil && z3_native_quests_load(quests, questData.bytes, questData.length);
        }
        z3_native_titles *titles = NULL;
        if (valid && stored[@"titles"] != nil) {
            id titleRecord = stored[@"titles"];
            valid = [titleRecord isKindOfClass:NSDictionary.class] && [titleRecord[@"version"] isEqual:@1] &&
                [titleRecord[@"states"] isKindOfClass:NSData.class] && [titleRecord[@"counts"] isKindOfClass:NSData.class];
            if (valid) {
                titles = [self createTitleSessionWithStates:titleRecord[@"states"] counts:titleRecord[@"counts"]];
                valid = titles != NULL;
            }
        }
        if (!valid) {
            z3_native_titles_destroy(titles);
            z3_native_quests_destroy(quests);
            z3_native_engine_destroy(restored);
            return NO;
        }
        [self releaseGameplayTouches];
        [self resetCombatPresentation];
        z3_native_engine_destroy(self.engine);
        self.engine = restored;
        z3_native_engine_seed_gameplay_rng(self.engine, (uint32_t)(int64_t)(CFAbsoluteTimeGetCurrent() * 1000.0));
        z3_native_quests_destroy(self.questSession);
        self.questSession = quests;
        z3_native_titles_destroy(self.titleSession);
        self.titleSession = titles;
        self.engineMapLoaded = YES;
        self.restoringEngine = YES;
        self.mapIndex = map;
        self.mapImage = [self mapImageFromAssets];
        z3_native_game_start_new(self.gameState);
        return YES;
    }
    NSData *data = [[NSUserDefaults standardUserDefaults] dataForKey:@"zenonia.native.save"];
    BOOL valid = data != nil && z3_native_game_load(self.gameState, data.bytes, data.length);
    if (valid) {
        [self resetCombatPresentation];
        z3_native_quests_destroy(self.questSession);
        self.questSession = NULL;
        z3_native_titles_destroy(self.titleSession);
        self.titleSession = NULL;
    }
    return valid;
}

- (void)saveBeforeBackground:(NSNotification *)notification {
    (void)notification;
    if (self.screen == ZenoniaNativeScreenGameplay) {
        [self persistNativeGame];
    }
    [self releaseGameplayTouches];
}

- (void)resignActive:(NSNotification *)notification {
    (void)notification;
    [self.simulationTimer invalidate];
    self.simulationTimer = nil;
    z3_native_scheduler_destroy(self.simulationScheduler);
    self.simulationScheduler = NULL;
    [self releaseGameplayTouches];
}

- (BOOL)automationFlag:(NSString *)flag {
    if ([[NSProcessInfo processInfo].arguments containsObject:flag]) {
        return YES;
    }
    NSDictionary<NSString *, NSString *> *environmentNames = @{
        @"--auto-menu": @"ZENONIA_NATIVE_AUTO_MENU",
        @"--auto-new-game": @"ZENONIA_NATIVE_AUTO_NEW_GAME",
        @"--auto-continue": @"ZENONIA_NATIVE_AUTO_CONTINUE",
        @"--auto-attack": @"ZENONIA_NATIVE_AUTO_ATTACK",
    };
    return [[NSProcessInfo processInfo].environment[environmentNames[flag]] boolValue];
}

- (void)hidePresentationViews {
    self.bootView.hidden = YES;
    self.logoView.hidden = YES;
    self.titlePzxView.hidden = YES;
    self.menuChromeView.hidden = YES;
    self.continueButton.hidden = YES;
    self.freshGameView.hidden = YES;
    self.pzxContinueView.hidden = YES;
    self.pzxNewGameView.hidden = YES;
   self.introView.hidden = YES;
   self.introLabel.hidden = YES;
    self.terrainBackView.hidden = YES;
    for (UIButton *button in self.menuButtons) { button.hidden = YES; }
    self.classSelectPanel.hidden = YES;
    self.optionsPanel.hidden = YES;
    self.infoPanel.hidden = YES;
    self.introSkipButton.hidden = YES;
}

- (void)showBootLogo {
    self.screen = ZenoniaNativeScreenBootLogo;
    self.startedAt = CACurrentMediaTime();
    self.backgroundView.image = nil;
    [self hidePresentationViews];
    self.contentView.backgroundColor = UIColor.whiteColor;
    self.bootView.image = [self asset:@"ui_logo_gamevil"];
    self.bootView.hidden = NO;
    self.touchLabel.hidden = YES;
    self.copyrightLabel.hidden = YES;
    self.versionLabel.hidden = YES;
    [self setGameControlsHidden:YES];
}

- (void)showTitle {
    self.screen = ZenoniaNativeScreenTitle;
    self.startedAt = CACurrentMediaTime();
    z3_native_game_show_title(self.gameState);
    [self hidePresentationViews];
    self.contentView.backgroundColor = UIColor.blackColor;
    self.backgroundView.image = [self asset:@"ui_menu_back0"];
    self.logoView.image = [self asset:@"ui_title_logo5"];
    self.logoView.hidden = NO;
    self.menuChromeView.image = nil;
    self.continueButton.image = nil;
    self.freshGameView.image = nil;
    self.touchLabel.hidden = NO;
    self.copyrightLabel.hidden = NO;
    self.versionLabel.hidden = NO;
    [self setGameControlsHidden:YES];
}

- (void)buildMenuButtons {
    NSMutableArray<UIButton *> *buttons = [NSMutableArray array];
    NSArray<NSString *> *arts = @[@"ui_menu_newgame", @"ui_menu_continue", @"ui_menu_options",
                                  @"ui_menu_community", @"ui_menu_help", @"ui_menu_about"];
    NSArray<NSString *> *fallbackTitles = @[@"New", @"Continue", @"Options", @"Community", @"Help", @"About"];
    NSArray<NSNumber *> *stringIDs = @[@363, @362, @364, @366, @365, @0];
    for (NSUInteger index = 0; index < arts.count; index++) {
        UIButton *button = [UIButton buttonWithType:UIButtonTypeCustom];
        UIImage *art = [self asset:arts[index]];
        button.adjustsImageWhenHighlighted = NO;
        button.showsTouchWhenHighlighted = NO;
        button.hidden = YES;
        button.accessibilityLabel = fallbackTitles[index];
        if (art != nil) {
            [button setImage:art forState:UIControlStateNormal];
            button.imageView.contentMode = UIViewContentModeScaleToFill;
        } else {
            button.backgroundColor = [UIColor colorWithWhite:0.05 alpha:0.85];
            button.layer.borderColor = [UIColor colorWithWhite:0.85 alpha:0.9].CGColor;
            button.layer.borderWidth = 1.0;
            NSString *title = fallbackTitles[index];
            if (stringIDs[index].unsignedIntegerValue > 0) {
                title = [self nativeStringAtIndex:stringIDs[index].unsignedIntegerValue] ?: title;
            }
            [button setTitle:title forState:UIControlStateNormal];
            [button setTitleColor:UIColor.whiteColor forState:UIControlStateNormal];
            button.titleLabel.font = [UIFont boldSystemFontOfSize:13.0];
        }
        [self.contentView addSubview:button];
        [buttons addObject:button];
    }
    self.menuButtons = [buttons copy];
    [self.menuButtons[0] addTarget:self action:@selector(newGamePressed) forControlEvents:UIControlEventTouchUpInside];
    [self.menuButtons[1] addTarget:self action:@selector(continuePressed) forControlEvents:UIControlEventTouchUpInside];
    [self.menuButtons[2] addTarget:self action:@selector(optionsPressed) forControlEvents:UIControlEventTouchUpInside];
    [self.menuButtons[3] addTarget:self action:@selector(communityPressed) forControlEvents:UIControlEventTouchUpInside];
    [self.menuButtons[4] addTarget:self action:@selector(helpPressed) forControlEvents:UIControlEventTouchUpInside];
    [self.menuButtons[5] addTarget:self action:@selector(aboutPressed) forControlEvents:UIControlEventTouchUpInside];
}

- (UIImage *)popupChromeImage {
    UIImage *top = [self uiSheetFrame:@"com_Popup" frame:11];
    UIImage *middle = [self uiSheetFrame:@"com_Popup" frame:12];
    UIImage *bottom = [self uiSheetFrame:@"com_Popup" frame:13];
    if (top == nil || middle == nil || bottom == nil) { return nil; }
    UIGraphicsBeginImageContextWithOptions(CGSizeMake(480, 320), NO, 1);
    CGFloat x = (480.0 - top.size.width) / 2.0;
    [top drawAtPoint:CGPointMake(x, 12.0)];
    CGFloat middleTop = 12.0 + top.size.height;
    CGFloat middleBottom = 320.0 - 12.0 - bottom.size.height;
    for (CGFloat row = middleTop; row < middleBottom; row += middle.size.height) {
        [middle drawAtPoint:CGPointMake(x, row)];
    }
    [bottom drawAtPoint:CGPointMake(x, middleBottom)];
    UIImage *image = UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    return image;
}

- (CGRect)popupChromeRect {
    UIImage *top = [self uiSheetFrame:@"com_Popup" frame:11];
    CGFloat width = top != nil ? top.size.width : 320.0;
    return CGRectMake((480.0 - width) / 2.0, 12.0, width, 296.0);
}

- (UILabel *)panelLabel:(NSString *)text {
    UILabel *label = [UILabel new];
    label.text = text;
    label.textColor = UIColor.whiteColor;
    label.font = [UIFont systemFontOfSize:11.0];
    label.backgroundColor = UIColor.clearColor;
    return label;
}

- (UIButton *)inertEntryButton:(NSString *)text {
    UIButton *button = [UIButton buttonWithType:UIButtonTypeCustom];
    [button setTitle:text forState:UIControlStateNormal];
    [button setTitleColor:[UIColor colorWithWhite:0.7 alpha:0.6] forState:UIControlStateNormal];
    button.titleLabel.font = [UIFont systemFontOfSize:11.0];
    button.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
    button.backgroundColor = UIColor.clearColor;
    return button;
}

- (void)buildOptionsPanel {
    self.optionsPanel = [UIImageView new];
    self.optionsPanel.image = [self popupChromeImage];
    self.optionsPanel.backgroundColor = self.optionsPanel.image == nil
        ? [UIColor colorWithWhite:0.0 alpha:0.92]
        : UIColor.clearColor;
    self.optionsPanel.userInteractionEnabled = YES;
    self.optionsPanel.hidden = YES;
    self.optionsPanel.layer.zPosition = 920.0;
    [self.contentView addSubview:self.optionsPanel];

    UIButton *close = [UIButton buttonWithType:UIButtonTypeCustom];
    [close setImage:[self asset:@"close_button"] forState:UIControlStateNormal];
    [close addTarget:self action:@selector(closeOptionsPressed) forControlEvents:UIControlEventTouchUpInside];
    close.accessibilityLabel = @"Close options";
    [self.optionsPanel addSubview:close];

    UILabel *title = [self panelLabel:[self nativeStringAtIndex:309] ?: @"OPTIONS"];
    title.textAlignment = NSTextAlignmentCenter;
    title.font = [UIFont boldSystemFontOfSize:13.0];
    [self.optionsPanel addSubview:title];

    NSArray<NSNumber *> *inertIDs = @[@308, @309, @310, @311, @317, @319, @320];
    for (NSUInteger index = 0; index < inertIDs.count; index++) {
        NSString *text = [self nativeStringAtIndex:inertIDs[index].unsignedIntegerValue] ?: @"—";
        UIButton *entry = [self inertEntryButton:text];
        entry.tag = inertIDs[index].integerValue;
        [self.optionsPanel addSubview:entry];
    }

    UILabel *bgmLabel = [self panelLabel:[self nativeStringAtIndex:312] ?: @"BGM"];
    [self.optionsPanel addSubview:bgmLabel];
    self.bgmSwitch = [[UISwitch alloc] init];
    self.bgmSwitch.on = self.optionBGM;
    [self.bgmSwitch addTarget:self action:@selector(bgmChanged:) forControlEvents:UIControlEventValueChanged];
    [self.optionsPanel addSubview:self.bgmSwitch];

    UILabel *sfxLabel = [self panelLabel:[self nativeStringAtIndex:313] ?: @"SFX"];
    [self.optionsPanel addSubview:sfxLabel];
    self.sfxSwitch = [[UISwitch alloc] init];
    self.sfxSwitch.on = self.optionSFX;
    [self.sfxSwitch addTarget:self action:@selector(sfxChanged:) forControlEvents:UIControlEventValueChanged];
    [self.optionsPanel addSubview:self.sfxSwitch];

    UILabel *vibrationLabel = [self panelLabel:[self nativeStringAtIndex:314] ?: @"Vibration"];
    [self.optionsPanel addSubview:vibrationLabel];

    UILabel *qualityLabel = [self panelLabel:[self nativeStringAtIndex:315] ?: @"Quality"];
    [self.optionsPanel addSubview:qualityLabel];
    NSString *qualityHigh = [self nativeStringAtIndex:328] ?: @"High";
    self.qualityControl = [[UISegmentedControl alloc] initWithItems:@[
        ([self nativeStringAtIndex:325] ?: @"Minimum"),
        ([self nativeStringAtIndex:326] ?: @"Low"),
        ([self nativeStringAtIndex:327] ?: @"Mid"),
        qualityHigh]];
    self.qualityControl.selectedSegmentIndex = MIN(MAX(self.optionQuality, 0), 3);
    [self.qualityControl setTitleTextAttributes:@{NSFontAttributeName: [UIFont systemFontOfSize:8.0]}
                                       forState:UIControlStateNormal];
    [self.qualityControl addTarget:self action:@selector(qualityChanged:) forControlEvents:UIControlEventValueChanged];
    [self.optionsPanel addSubview:self.qualityControl];

    UILabel *speedLabel = [self panelLabel:[self nativeStringAtIndex:316] ?: @"Speed"];
    [self.optionsPanel addSubview:speedLabel];
    NSString *speedFast = [self nativeStringAtIndex:324] ?: @"Fast";
    self.speedControl = [[UISegmentedControl alloc] initWithItems:@[
        ([self nativeStringAtIndex:323] ?: @"Slow"),
        speedFast]];
    self.speedControl.selectedSegmentIndex = MIN(MAX(self.optionSpeed, 0), 1);
    [self.speedControl setTitleTextAttributes:@{NSFontAttributeName: [UIFont systemFontOfSize:8.0]}
                                     forState:UIControlStateNormal];
    [self.speedControl addTarget:self action:@selector(speedChanged:) forControlEvents:UIControlEventValueChanged];
    [self.optionsPanel addSubview:self.speedControl];

    UILabel *dpadLabel = [self panelLabel:[self nativeStringAtIndex:318] ?: @"D-Pad opacity"];
    [self.optionsPanel addSubview:dpadLabel];
    self.dpadOpacityValueLabel = [self panelLabel:[NSString stringWithFormat:@"%.0f%%", self.optionDPadOpacity * 100.0]];
    [self.optionsPanel addSubview:self.dpadOpacityValueLabel];
    self.dpadOpacitySlider = [[UISlider alloc] init];
    self.dpadOpacitySlider.minimumValue = 0.2;
    self.dpadOpacitySlider.maximumValue = 1.0;
    self.dpadOpacitySlider.value = self.optionDPadOpacity;
    [self.dpadOpacitySlider addTarget:self action:@selector(dpadOpacityChanged:) forControlEvents:UIControlEventValueChanged];
    [self.optionsPanel addSubview:self.dpadOpacitySlider];
    self.optionRowLabels = @[bgmLabel, sfxLabel, vibrationLabel, qualityLabel, speedLabel, dpadLabel];
}

- (void)buildInfoPanel {
    self.infoPanel = [UIImageView new];
    self.infoPanel.image = [self popupChromeImage];
    self.infoPanel.backgroundColor = self.infoPanel.image == nil
        ? [UIColor colorWithWhite:0.0 alpha:0.92]
        : UIColor.clearColor;
    self.infoPanel.userInteractionEnabled = YES;
    self.infoPanel.hidden = YES;
    self.infoPanel.layer.zPosition = 920.0;
    [self.contentView addSubview:self.infoPanel];

    UIButton *close = [UIButton buttonWithType:UIButtonTypeCustom];
    [close setImage:[self asset:@"close_button"] forState:UIControlStateNormal];
    [close addTarget:self action:@selector(closeInfoPressed) forControlEvents:UIControlEventTouchUpInside];
    close.accessibilityLabel = @"Close panel";
    [self.infoPanel addSubview:close];

    self.infoTitleLabel = [self panelLabel:@""];
    self.infoTitleLabel.textAlignment = NSTextAlignmentCenter;
    self.infoTitleLabel.font = [UIFont boldSystemFontOfSize:13.0];
    [self.infoPanel addSubview:self.infoTitleLabel];

    self.infoTextLabel = [UILabel new];
    self.infoTextLabel.textColor = UIColor.whiteColor;
    self.infoTextLabel.font = [UIFont systemFontOfSize:10.0];
    self.infoTextLabel.numberOfLines = 0;
    self.infoTextLabel.lineBreakMode = NSLineBreakByWordWrapping;
    self.infoTextLabel.backgroundColor = UIColor.clearColor;
    [self.infoPanel addSubview:self.infoTextLabel];
}

- (void)buildClassSelectPanel {
    self.classSelectPanel = [UIView new];
    self.classSelectPanel.backgroundColor = [UIColor colorWithWhite:0.0 alpha:0.9];
    self.classSelectPanel.hidden = YES;
    [self.contentView addSubview:self.classSelectPanel];

    self.classTitleLabel = [self panelLabel:[self nativeStringAtIndex:363] ?: @"New"];
    self.classTitleLabel.textAlignment = NSTextAlignmentCenter;
    self.classTitleLabel.font = [UIFont boldSystemFontOfSize:14.0];
    [self.classSelectPanel addSubview:self.classTitleLabel];

    NSMutableArray<UIButton *> *rows = [NSMutableArray array];
    NSMutableArray<UIView *> *swatches = [NSMutableArray array];
    NSMutableArray<UILabel *> *names = [NSMutableArray array];
    NSMutableArray<UILabel *> *descs = [NSMutableArray array];
    NSArray<NSString *> *fallbackNames = @[@"Sword Knight", @"Shadow Hunter", @"Mechanic Launcher", @"Nature Shaman"];
    NSArray<NSString *> *descriptions = @[
        @"Tenacious melee class wielding the finest sword.",
        @"Agile melee class favoring swift attacks using both hands.",
        @"Fusion long-range class firing deadly mechanical weapons.",
        @"Mystical long-rang class who uses natural magic and totems."];
    NSArray<UIColor *> *colors = @[
        [UIColor colorWithRed:0.35 green:0.5 blue:0.75 alpha:1.0],
        [UIColor colorWithRed:0.5 green:0.3 blue:0.6 alpha:1.0],
        [UIColor colorWithRed:0.8 green:0.5 blue:0.15 alpha:1.0],
        [UIColor colorWithRed:0.25 green:0.6 blue:0.3 alpha:1.0]];
    for (NSUInteger index = 0; index < 4; index++) {
        UIButton *row = [UIButton buttonWithType:UIButtonTypeCustom];
        row.tag = index;
        row.backgroundColor = [UIColor colorWithWhite:0.12 alpha:1.0];
        row.layer.borderColor = [UIColor colorWithWhite:0.45 alpha:1.0].CGColor;
        row.layer.borderWidth = 1.0;
        [row addTarget:self action:@selector(classRowPressed:) forControlEvents:UIControlEventTouchUpInside];
        [self.classSelectPanel addSubview:row];
        [rows addObject:row];

        UIView *swatch = [UIView new];
        UIImage *preview = [self asset:[NSString stringWithFormat:@"class%03lu", (unsigned long)index]];
        swatch.backgroundColor = preview == nil ? colors[index] : UIColor.clearColor;
        swatch.layer.contents = (__bridge id)preview.CGImage;
        swatch.layer.contentsGravity = kCAGravityResizeAspect;
        swatch.layer.contentsScale = UIScreen.mainScreen.scale;
        swatch.layer.borderColor = UIColor.whiteColor.CGColor;
        swatch.layer.borderWidth = 1.0;
        swatch.userInteractionEnabled = NO;
        [row addSubview:swatch];
        [swatches addObject:swatch];

        UILabel *name = [self panelLabel:[self classNameAtIndex:index] ?: fallbackNames[index]];
        name.font = [UIFont boldSystemFontOfSize:12.0];
        [row addSubview:name];
        [names addObject:name];

        UILabel *desc = [self panelLabel:descriptions[index]];
        desc.font = [UIFont systemFontOfSize:9.0];
        desc.numberOfLines = 2;
        [row addSubview:desc];
        [descs addObject:desc];
    }
    self.classRowButtons = [rows copy];
    self.classSwatches = [swatches copy];
    self.classNameLabels = [names copy];
    self.classDescLabels = [descs copy];

    self.classConfirmButton = [UIButton buttonWithType:UIButtonTypeCustom];
    [self.classConfirmButton setImage:[self uiSheetFrame:@"com_Popup" frame:14] forState:UIControlStateNormal];
    [self.classConfirmButton addTarget:self action:@selector(classConfirmPressed) forControlEvents:UIControlEventTouchUpInside];
    [self.classSelectPanel addSubview:self.classConfirmButton];

    self.classCancelButton = [UIButton buttonWithType:UIButtonTypeCustom];
    [self.classCancelButton setTitle:[self nativeStringAtIndex:311] ?: @"Cancel" forState:UIControlStateNormal];
    [self.classCancelButton setTitleColor:UIColor.whiteColor forState:UIControlStateNormal];
    self.classCancelButton.titleLabel.font = [UIFont boldSystemFontOfSize:11.0];
    self.classCancelButton.backgroundColor = [UIColor colorWithWhite:0.2 alpha:1.0];
    self.classCancelButton.layer.borderColor = [UIColor colorWithWhite:0.6 alpha:1.0].CGColor;
    self.classCancelButton.layer.borderWidth = 1.0;
    [self.classCancelButton addTarget:self action:@selector(classCancelPressed) forControlEvents:UIControlEventTouchUpInside];
    [self.classSelectPanel addSubview:self.classCancelButton];
}

- (NSString *)classNameAtIndex:(NSUInteger)index {
    if (index > 3) { return nil; }
    NSString *path = [[NSBundle mainBundle] pathForResource:@"XlsPCNew" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *data = [NSData dataWithContentsOfFile:path];
    if (data == nil) { return nil; }
    uint8_t bytes[18] = {0};
    if (z3_native_gxl_field_copy(data.bytes, data.length, (uint32_t)index, 0, sizeof(bytes), bytes, sizeof(bytes)) == 0) {
        return nil;
    }
    NSUInteger length = 0;
    while (length < sizeof(bytes) && bytes[length] != 0) { length++; }
    return [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding];
}

- (void)showMenu {
    if (self.screen == ZenoniaNativeScreenGameplay) {
        [self persistNativeGame];
    }
    [self releaseGameplayTouches];
    self.screen = ZenoniaNativeScreenMenu;
    self.startedAt = CACurrentMediaTime();
    z3_native_game_show_menu(self.gameState);
    [self hidePresentationViews];
    self.backgroundView.image = [self asset:@"ui_menu_back0"];
    self.menuChromeView.image = [self asset:@"ui_menu_back1"];
    self.menuChromeView.hidden = NO;
    self.touchLabel.hidden = YES;
    self.copyrightLabel.hidden = YES;
    self.versionLabel.hidden = YES;
    [self setGameControlsHidden:YES];
    BOOL hasSave = [[NSUserDefaults standardUserDefaults] objectForKey:@"zenonia.native.engine.save"] != nil ||
        [[NSUserDefaults standardUserDefaults] dataForKey:@"zenonia.native.save"] != nil;
    NSArray<NSString *> *labels = @[
        [self nativeStringAtIndex:363] ?: @"New",
        [self nativeStringAtIndex:362] ?: @"Continue",
        [self nativeStringAtIndex:364] ?: @"Options",
        [self nativeStringAtIndex:366] ?: @"Community",
        [self nativeStringAtIndex:365] ?: @"Help",
        @"About"];
    for (NSUInteger index = 0; index < self.menuButtons.count; index++) {
        UIButton *button = self.menuButtons[index];
        button.hidden = NO;
        button.enabled = YES;
        button.alpha = 1.0;
        button.layer.borderWidth = 0.0;
        button.accessibilityLabel = labels[index];
        if ([button titleForState:UIControlStateNormal].length > 0) {
            [button setTitle:labels[index] forState:UIControlStateNormal];
        }
    }
    UIButton *newGameButton = self.menuButtons[0];
    newGameButton.layer.borderColor = [UIColor colorWithRed:1.0 green:0.85 blue:0.2 alpha:1.0].CGColor;
    newGameButton.layer.borderWidth = 2.0;
    UIButton *menuContinueButton = self.menuButtons[1];
    if (!hasSave) {
        menuContinueButton.enabled = NO;
        menuContinueButton.alpha = 0.35;
    }
    if ([self automationFlag:@"--auto-new-game"] ||
        [self automationFlag:@"--auto-continue"] ||
        [[[NSProcessInfo processInfo] environment][@"ZENONIA_NATIVE_AUTO_GAMEPLAY"] boolValue]) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.4 * NSEC_PER_SEC)),
                       dispatch_get_main_queue(), ^{
            if (self.screen == ZenoniaNativeScreenMenu) {
                if ([self automationFlag:@"--auto-continue"]) {
                    if ([self restoreNativeGame]) {
                        self.gameStartMode = @"CONTINUE";
                        [self showGameplay];
                    }
                } else {
                    [self beginNewGame];
                    if ([[[NSProcessInfo processInfo] environment][@"ZENONIA_NATIVE_AUTO_GAMEPLAY"] boolValue]) {
                        [self startNewGameWithClass:self.pendingClass];
                    }
                }
            }
        });
    }
    if ([[[NSProcessInfo processInfo] environment][@"ZENONIA_NATIVE_AUTO_OPTIONS"] boolValue]) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.4 * NSEC_PER_SEC)),
                       dispatch_get_main_queue(), ^{
            if (self.screen == ZenoniaNativeScreenMenu) {
                self.optionsPanel.hidden = NO;
            }
        });
    }
}

- (void)beginNewGame {
    self.pendingClass = self.selectedClass;
    [self showClassSelect];
}

- (void)showClassSelect {
    self.screen = ZenoniaNativeScreenClassSelect;
    [self hidePresentationViews];
    [self refreshClassSelection];
    self.classSelectPanel.hidden = NO;
    if ([self automationFlag:@"--auto-new-game"]) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.0 * NSEC_PER_SEC)),
                       dispatch_get_main_queue(), ^{
            if (self.screen == ZenoniaNativeScreenClassSelect) {
                [self startNewGameWithClass:self.pendingClass];
            }
        });
    }
}

- (void)refreshClassSelection {
    for (NSUInteger index = 0; index < self.classRowButtons.count; index++) {
        BOOL selected = (NSInteger)index == self.pendingClass;
        UIButton *row = self.classRowButtons[index];
        row.layer.borderColor = selected
            ? [UIColor colorWithRed:1.0 green:0.85 blue:0.2 alpha:1.0].CGColor
            : [UIColor colorWithWhite:0.45 alpha:1.0].CGColor;
        row.layer.borderWidth = selected ? 2.0 : 1.0;
    }
}

- (void)startNewGameWithClass:(NSInteger)classIndex {
    self.selectedClass = classIndex;
    [self resetCombatPresentation];
    z3_native_titles_destroy(self.titleSession);
    self.titleSession = [self createTitleSessionWithStates:[NSMutableData dataWithLength:48 * sizeof(int32_t)]
        counts:[NSMutableData dataWithLength:48 * sizeof(uint16_t)]];
    if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"]) {
        NSLog(@"Z3_TITLES initialized=%d", self.titleSession != NULL);
    }
    z3_native_quests_destroy(self.questSession);
    self.questSession = [self createQuestSession];
    self.restoringEngine = NO;
    self.gameStartMode = @"NEW GAME";
    z3_native_game_begin_intro(self.gameState);
    self.introEventIndex = 0;
    self.introEventTime = 0.0;
    self.introElapsed = 0.0;
    if (self.scriptVm != NULL) {
        z3_native_script_vm_destroy(self.scriptVm);
        self.scriptVm = NULL;
    }
    if (self.introScriptData != nil) {
        self.scriptVm = z3_native_script_vm_create(self.introScriptData.bytes,
                                                   self.introScriptData.length);
    }
    self.introEventCount = z3_native_script_event_count(self.introScriptData.bytes,
                                                        self.introScriptData.length,
                                                        self.dialogueData.bytes,
                                                        self.dialogueData.length);
    [self showIntro];
}

- (void)showIntro {
    self.screen = ZenoniaNativeScreenIntro;
    self.startedAt = CACurrentMediaTime();
    self.backgroundView.image = nil;
    [self hidePresentationViews];
    self.introView.image = [self frameAtIndex:0 inFrames:self.openingFrames];
    self.introView.hidden = NO;
    self.introLabel.hidden = NO;
    self.introLabel.text = [NSString stringWithFormat:@"NEW GAME  •  SCRIPT VM 001_001  •  0/%lu",
                            (unsigned long)self.introEventCount];
    self.introSkipButton.hidden = NO;
    self.touchLabel.hidden = YES;
    self.copyrightLabel.hidden = YES;
    self.versionLabel.hidden = YES;
    [self setGameControlsHidden:YES];
}

- (void)updateIntroPresentation {
    NSUInteger frameIndex = self.openingFrames.count == 0
        ? 0
        : (NSUInteger)(self.introElapsed / 0.18) % self.openingFrames.count;
    self.introView.image = [self frameAtIndex:frameIndex inFrames:self.openingFrames];
    if (self.introEventIndex >= self.introEventCount) {
        self.introLabel.text = [NSString stringWithFormat:@"NEW GAME  •  SCRIPT VM COMPLETE  •  %lu EVENTS",
                                (unsigned long)self.introEventCount];
        return;
    }
    z3_native_script_event_t event;
    if (!z3_native_script_event_info(self.introScriptData.bytes,
                                     self.introScriptData.length,
                                     self.dialogueData.bytes,
                                     self.dialogueData.length,
                                     (uint32_t)self.introEventIndex,
                                     &event)) {
        self.introLabel.text = [NSString stringWithFormat:@"NEW GAME  •  SCRIPT VM 001_001  •  EVENT %lu/%lu",
                                (unsigned long)self.introEventIndex,
                                (unsigned long)self.introEventCount];
        return;
    }
    self.introLabel.text = [NSString stringWithFormat:@"NEW GAME  •  SCRIPT VM 001_001  •  EVENT %lu/%lu  •  KIND %u",
                            (unsigned long)(self.introEventIndex + 1),
                            (unsigned long)self.introEventCount,
                            event.kind];
}

- (void)finishIntro {
    if (self.screen != ZenoniaNativeScreenIntro) {
        return;
    }
    z3_native_game_start_new(self.gameState);
    [self showGameplay];
}

- (void)skipIntroPressed {
    if (self.scriptVm != NULL && z3_native_script_vm_skip(self.scriptVm, 1)) {
        self.introEventIndex = self.introEventCount;
        self.introEventTime = 0.0;
        [self updateIntroPresentation];
        return;
    }
    [self finishIntro];
}

- (void)newGamePressed {
    if (self.screen != ZenoniaNativeScreenMenu) { return; }
    NSLog(@"Z3_MENU event=0x36 new_game");
    [self beginNewGame];
}

- (void)continuePressed {
    if (self.screen != ZenoniaNativeScreenMenu || !self.menuButtons[1].enabled) { return; }
    NSLog(@"Z3_MENU event=0x35 continue");
    if ([self restoreNativeGame]) {
        self.gameStartMode = @"CONTINUE";
        [self showGameplay];
    }
}

- (void)optionsPressed {
    if (self.screen != ZenoniaNativeScreenMenu) { return; }
    NSLog(@"Z3_MENU event=0x34 options");
    self.optionsPanel.hidden = NO;
}

- (void)communityPressed {
    if (self.screen != ZenoniaNativeScreenMenu) { return; }
    NSLog(@"Z3_MENU event=0x33 community");
    [self showInfoPanelWithTitle:[self nativeStringAtIndex:366] ?: @"Community"
                            text:@"Community content is delivered through the engine UI bridge (menu event 0x33) in the original build."];
}

- (void)helpPressed {
    if (self.screen != ZenoniaNativeScreenMenu) { return; }
    NSLog(@"Z3_MENU event=0x32 help");
    [self showInfoPanelWithTitle:[self nativeStringAtIndex:365] ?: @"Help"
                            text:@"Help pages are rendered by the engine UI bridge (menu event 0x32) in the original build."];
}

- (void)aboutPressed {
    if (self.screen != ZenoniaNativeScreenMenu) { return; }
    NSLog(@"Z3_MENU event=0x30 about");
    [self showInfoPanelWithTitle:@"About"
                            text:@"ZENONIA 3 (v1.2.1) — About is posted to the engine UI bridge (menu event 0x30) in the original build."];
}

- (void)closeOptionsPressed {
    self.optionsPanel.hidden = YES;
}

- (void)closeInfoPressed {
    self.infoPanel.hidden = YES;
}

- (void)showInfoPanelWithTitle:(NSString *)title text:(NSString *)text {
    self.infoTitleLabel.text = title;
    self.infoTextLabel.text = text;
    self.infoPanel.hidden = NO;
}

- (void)classRowPressed:(UIButton *)sender {
    self.pendingClass = sender.tag;
    [self refreshClassSelection];
}

- (void)classConfirmPressed {
    if (self.screen != ZenoniaNativeScreenClassSelect) { return; }
    [self startNewGameWithClass:self.pendingClass];
}

- (void)classCancelPressed {
    if (self.screen != ZenoniaNativeScreenClassSelect) { return; }
    [self showMenu];
}

- (void)bgmChanged:(UISwitch *)sender {
    self.optionBGM = sender.on;
    [[NSUserDefaults standardUserDefaults] setBool:sender.on forKey:@"zenonia.native.option.bgm"];
}

- (void)sfxChanged:(UISwitch *)sender {
    self.optionSFX = sender.on;
    [[NSUserDefaults standardUserDefaults] setBool:sender.on forKey:@"zenonia.native.option.sfx"];
}

- (void)qualityChanged:(UISegmentedControl *)sender {
    self.optionQuality = sender.selectedSegmentIndex;
    [[NSUserDefaults standardUserDefaults] setInteger:sender.selectedSegmentIndex forKey:@"zenonia.native.option.quality"];
}

- (void)speedChanged:(UISegmentedControl *)sender {
    self.optionSpeed = sender.selectedSegmentIndex;
    [[NSUserDefaults standardUserDefaults] setInteger:sender.selectedSegmentIndex forKey:@"zenonia.native.option.speed"];
}

- (void)dpadOpacityChanged:(UISlider *)sender {
    self.optionDPadOpacity = sender.value;
    self.gameDpadView.alpha = sender.value;
    self.dpadOpacityValueLabel.text = [NSString stringWithFormat:@"%.0f%%", sender.value * 100.0];
    [[NSUserDefaults standardUserDefaults] setDouble:sender.value forKey:@"zenonia.native.option.dpad"];
}

- (void)refreshMinimap {
    self.minimapView.image = nil;
    self.minimapWorldSize = CGSizeZero;
    for (UIView *view in self.minimapQuestViews.allValues) { [view removeFromSuperview]; }
    self.minimapQuestViews = [NSMutableDictionary dictionary];
    self.minimapQuestRefresh = 0;
    NSString *npcPath = [[NSBundle mainBundle] pathForResource:@"XlsNPC" ofType:@"zt1" inDirectory:@"native-assets"];
    self.minimapNpcTable = npcPath == nil ? nil : [NSData dataWithContentsOfFile:npcPath];
    uint8_t enabled = 0;
    size_t fieldLength = z3_native_gxl_field_copy(self.mapData.bytes, self.mapData.length,
                                                 (uint32_t)self.mapIndex, 36, 1, &enabled, sizeof(enabled));
    if (fieldLength != 1 || enabled != 1) {
        return;
    }
    NSData *layout = [self mapLayoutDataNamed:[NSString stringWithFormat:@"map_%03lu", (unsigned long)self.mapIndex]];
    uint32_t width = 0;
    uint32_t height = 0;
    size_t length = z3_native_minimap_rgba(layout.bytes, layout.length, NULL, 0, &width, &height);
    if (length == 0 || width == 0 || height == 0) {
        return;
    }
    NSMutableData *pixels = [NSMutableData dataWithLength:length];
    if (z3_native_minimap_rgba(layout.bytes, layout.length, pixels.mutableBytes, length, &width, &height) != length) {
        return;
    }
    self.minimapView.image = [self rgbaImageWithData:pixels width:width height:height];
    self.minimapWorldSize = CGSizeMake(width * 16.0, height * 16.0);
}

- (void)showGameplay {
    self.logicalDrawPending = NO;
    self.screen = ZenoniaNativeScreenGameplay;
    [self hidePresentationViews];
    if (self.mapImage == nil) {
        NSString *mapOverride =
            [[NSProcessInfo processInfo] environment][@"ZENONIA_NATIVE_MAP"];
        self.mapIndex = 1;
        if (mapOverride.length > 0) {
            NSInteger parsed = [mapOverride integerValue];
            self.mapIndex = (NSUInteger)MAX(1, MIN(parsed, 999));
        } else {
            NSInteger storedMap =
                [[NSUserDefaults standardUserDefaults] integerForKey:@"ZenoniaMap"];
            if (storedMap >= 1 && storedMap <= 999) {
                self.mapIndex = (NSUInteger)storedMap;
            }
        }
        self.mapImage = [self mapImageFromAssets];
    }
    self.backgroundView.image = nil;
    self.terrainBackView.image = nil;
    [self loadTerrainSplitImages];
    self.gameHudLabel.text =
        [NSString stringWithFormat:@"MAP %03lu", (unsigned long)self.mapIndex];
    self.logoView.image = nil;
    self.menuChromeView.image = nil;
    self.continueButton.image = nil;
    self.freshGameView.image = nil;
    self.gameDpadView.image = [self asset:@"ui_dpad"];
    self.gameAttackView.image = [self asset:@"ui_attack"];
    self.gameMenuView.image = [self asset:@"ui_menu"];
    if (self.playerHeadFrames == nil) {
        NSInteger classIndex = self.selectedClass;
        NSString *partSuffix = [NSString stringWithFormat:@"%ld_000", (long)classIndex];
        NSArray<UIImage *> *head = [self pzdFramesForAsset:[NSString stringWithFormat:@"pc_head_%@", partSuffix]];
        NSArray<UIImage *> *armor = [self pzdFramesForAsset:[NSString stringWithFormat:@"pc_armor_%@", partSuffix]];
        NSArray<UIImage *> *hand = [self pzdFramesForAsset:[NSString stringWithFormat:@"pc_side_hand_%@", partSuffix]];
        NSArray<UIImage *> *weapon = [self pzdFramesForAsset:[NSString stringWithFormat:@"pc_weapon_%@", partSuffix]];
        NSArray<UIImage *> *effect = [self pzdFramesForAsset:[NSString stringWithFormat:@"pc_effect_%@", partSuffix]];
        NSString *headAsset = head.count > 0 ? [NSString stringWithFormat:@"pc_head_%@", partSuffix] : @"pc_head_0_000";
        NSString *armorAsset = armor.count > 0 ? [NSString stringWithFormat:@"pc_armor_%@", partSuffix] : @"pc_armor_0_000";
        NSString *handAsset = hand.count > 0 ? [NSString stringWithFormat:@"pc_side_hand_%@", partSuffix] : @"pc_side_hand_0_000";
        NSString *weaponAsset = weapon.count > 0 ? [NSString stringWithFormat:@"pc_weapon_%@", partSuffix] : @"pc_weapon_0_000";
        NSString *effectAsset = effect.count > 0 ? [NSString stringWithFormat:@"pc_effect_%@", partSuffix] : @"pc_effect_0_000";
        self.playerHeadFrames = head.count > 0 ? head : [self pzdFramesForAsset:@"pc_head_0_000"];
        self.playerArmorFrames = armor.count > 0 ? armor : [self pzdFramesForAsset:@"pc_armor_0_000"];
        self.playerHandFrames = hand.count > 0 ? hand : [self pzdFramesForAsset:@"pc_side_hand_0_000"];
        self.playerWeaponFrames = weapon.count > 0 ? weapon : [self pzdFramesForAsset:@"pc_weapon_0_000"];
        self.playerEffectFrames = effect.count > 0 ? effect : [self pzdFramesForAsset:@"pc_effect_0_000"];
        self.playerCostumeAssets = @[headAsset, armorAsset, weaponAsset, handAsset, effectAsset];
        NSString *pzaName = [NSString stringWithFormat:@"pc_%03lu", (long)classIndex];
        NSString *pzaPath = [[NSBundle mainBundle] pathForResource:pzaName
                                                             ofType:@"pza"
                                                        inDirectory:@"native-assets"];
        if (pzaPath == nil) {
            pzaPath = [[NSBundle mainBundle] pathForResource:@"pc_000"
                                                      ofType:@"pza"
                                                 inDirectory:@"native-assets"];
        }
        self.playerPzaData = pzaPath == nil ? nil : [NSData dataWithContentsOfFile:pzaPath];
        self.playerPzaFrameCount = z3_native_pza_entry_count(self.playerPzaData.bytes,
                                                             self.playerPzaData.length,
                                                             0);
        self.playerAnimation = z3_native_animation_create(self.playerPzaData.bytes, self.playerPzaData.length, 35);
        if (self.playerPzaData != nil) {
            self.playerCostume = z3_native_costume_create(self.playerPzaData.bytes, self.playerPzaData.length);
        }
        if (self.playerCostume != NULL) {
            for (uint32_t layer = 0; layer < 5; layer++) {
                z3_native_pzf *layout = [self cachedPlayerPzfForAsset:self.playerCostumeAssets[layer]];
                if (layout != NULL) { z3_native_costume_set_part(self.playerCostume, layer, layout); }
            }
        }
        NSLog(@"Z3_COSTUME created=%d class=%ld parts=%@", self.playerCostume != NULL, (long)classIndex, self.playerCostumeAssets);
    }
    self.playerEffectFrame = 0;
    self.playerEffectTime = 0.0;
    if (self.gameState != NULL && self.mapImage != nil) {
        z3_native_game_set_world_size(self.gameState,
                                      (float)self.mapImage.size.width,
                                      (float)self.mapImage.size.height);
    }
    [self prepareEngineForCurrentMap];
    [self refreshMinimap];
    NSString *mapName = [self nativeMapNameAtIndex:self.mapIndex];
    self.gameHudLabel.text = [NSString stringWithFormat:@"%@   HP 100   LV 1   %@",
                              self.gameStartMode ?: @"GAMEPLAY",
                              mapName ?: @"Outer Iris"];
    self.touchLabel.hidden = YES;
    self.copyrightLabel.hidden = YES;
    self.versionLabel.hidden = YES;
    [self setGameControlsHidden:NO];
    [self latchScreenEffects];
    [self startScriptDialogue];
    [self updateGameplayFrame];
    if (self.gameStartMode.length > 0) {
        [self persistNativeGame];
    }
    if ([self automationFlag:@"--auto-attack"]) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.8 * NSEC_PER_SEC)),
                       dispatch_get_main_queue(), ^{
            if (self.screen == ZenoniaNativeScreenGameplay) {
                [self triggerAttack];
            }
        });
    }
}

- (BOOL)loadPlayerStatTables:(z3_native_engine *)engine {
    NSString *newPath = [[NSBundle mainBundle] pathForResource:@"XlsPCNew" ofType:@"zt1" inDirectory:@"native-assets"];
    NSString *upPath = [[NSBundle mainBundle] pathForResource:@"XlsPCStatUp" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *newData = newPath == nil ? nil : [NSData dataWithContentsOfFile:newPath];
    NSData *upData = upPath == nil ? nil : [NSData dataWithContentsOfFile:upPath];
    return z3_native_engine_load_player_stat_tables(engine, newData.bytes, newData.length, upData.bytes, upData.length);
}

- (void)loadMobAnimationsForEngine:(z3_native_engine *)engine layout:(NSData *)layout {
    if (engine == NULL || layout.length == 0) { return; }
    uint32_t count = z3_native_map_placement_count(layout.bytes, layout.length, 1);
    NSMutableSet *loaded = [NSMutableSet set];
    for (uint32_t i = 0; i < count; i++) {
        z3_native_map_placement_t placement = {0};
        z3_native_map_character_state_t state = {0};
        if (!z3_native_map_placement_at(layout.bytes, layout.length, 1, i, &placement) ||
            !z3_native_map_character_state(layout.bytes, layout.length, i, &state) ||
            state.category != 0) { continue; }
        uint32_t sprite = placement.sprite_id;
        if ([loaded containsObject:@(sprite)]) { continue; }
        [loaded addObject:@(sprite)];
        NSString *path = [[NSBundle mainBundle] pathForResource:[NSString stringWithFormat:@"char_%03u", sprite]
                                                         ofType:@"pzx"
                                                    inDirectory:@"native-assets"];
        NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
        if (data == nil || !z3_native_engine_load_mob_animation(engine, (uint16_t)sprite, data.bytes, data.length)) {
            NSLog(@"Z3_COMBAT animation unavailable sprite=%u", sprite);
        }
    }
}

- (void)prepareEngineForCurrentMap {
    for (NSValue *value in self.combatHitLines) { z3_native_hit_line_destroy(value.pointerValue); }
    [self.combatHitLines removeAllObjects];
    self.weatherMapIndex = 0;
    if (self.engine == NULL) {
        return;
    }
    NSString *npcPath = [[NSBundle mainBundle] pathForResource:@"XlsNPC" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *npcTable = npcPath == nil ? nil : [NSData dataWithContentsOfFile:npcPath];
    z3_native_engine_load_npc_movement_table(self.engine, npcTable.bytes, npcTable.length);
    NSString *monsterPath = [[NSBundle mainBundle] pathForResource:@"XlsChar" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *monsterTable = monsterPath == nil ? nil : [NSData dataWithContentsOfFile:monsterPath];
    z3_native_engine_load_monster_movement_table(self.engine, monsterTable.bytes, monsterTable.length);
    if (!self.restoringEngine) {
        self.engineMapLoaded = NO;
        NSString *layoutName = [NSString stringWithFormat:@"map_%03lu", (unsigned long)self.mapIndex];
        NSData *layout = [self mapLayoutDataNamed:layoutName];
        [self loadMobAnimationsForEngine:self.engine layout:layout];
        if (layout != nil) {
            self.engineMapLoaded = z3_native_engine_load_map(self.engine,
                                                             layout.bytes,
                                                             layout.length,
                                                             (z3_native_u32)self.mapIndex);
        }
        if (!self.engineMapLoaded && self.mapImage != nil) {
            z3_native_engine_command(self.engine,
                                     6,
                                     0.0f,
                                     0.0f,
                                     (float)self.mapImage.size.width,
                                     (float)self.mapImage.size.height);
        }
        uint32_t walkFrames = (uint32_t)self.playerPzaFrameCount;
        z3_native_engine_set_motion_frame_counts(self.engine,
                                                 walkFrames,
                                                 walkFrames,
                                                 walkFrames);
        [self applyAuthenticSpawnForCurrentMap];
        z3_native_engine_command(self.engine, 3, 0.0f, 0.0f, 0.0f, 0.0f);
        if ([self.gameStartMode isEqualToString:@"NEW GAME"]) {
            NSString *itemPath = [[NSBundle mainBundle] pathForResource:@"XlsItem" ofType:@"zt1" inDirectory:@"native-assets"];
            NSString *dropPath = [[NSBundle mainBundle] pathForResource:@"XlsDropItem" ofType:@"zt1" inDirectory:@"native-assets"];
            NSData *items = itemPath == nil ? nil : [NSData dataWithContentsOfFile:itemPath];
            NSData *drops = dropPath == nil ? nil : [NSData dataWithContentsOfFile:dropPath];
            BOOL initialized = z3_native_engine_load_item_table(self.engine, items.bytes, items.length) &&
                z3_native_engine_initialize_inventory(self.engine, drops.bytes, drops.length, (uint8_t)self.selectedClass);
            if (!initialized) { NSLog(@"Z3_INVENTORY initialization failed"); }
            if (![self loadPlayerStatTables:self.engine] || !z3_native_engine_initialize_resources(self.engine, (uint8_t)self.selectedClass)) {
                NSLog(@"Z3_RESOURCES initialization failed");
            }
        }
    }
    z3_native_player_attack_state_t attack = {0};
    if (!z3_native_engine_player_attack_state(self.engine, &attack)) {
        NSString *newPath = [[NSBundle mainBundle] pathForResource:@"XlsPCNew" ofType:@"zt1" inDirectory:@"native-assets"];
        NSString *actionPath = [[NSBundle mainBundle] pathForResource:@"XlsPCAction" ofType:@"zt1" inDirectory:@"native-assets"];
        NSData *newData = [NSData dataWithContentsOfFile:newPath];
        NSData *actionData = [NSData dataWithContentsOfFile:actionPath];
        if (!z3_native_engine_load_player_attack_data(self.engine, newData.bytes, newData.length,
            actionData.bytes, actionData.length, self.playerPzaData.bytes, self.playerPzaData.length, (uint8_t)self.selectedClass)) {
            NSLog(@"Z3_ATTACK data initialization failed");
        }
    }
    self.restoringEngine = NO;
    [self rebuildPlacementViews];
    if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
        [self automationFlag:@"--preview-combat"] && z3_native_engine_combat_support(self.engine) == Z3_COMBAT_NOT_INITIALIZED) {
        NSString *balancePath = [[NSBundle mainBundle] pathForResource:@"XlsBalance" ofType:@"zt1" inDirectory:@"native-assets"];
        NSData *balance = [NSData dataWithContentsOfFile:balancePath];
        BOOL loaded = z3_native_engine_load_combat_tables(self.engine, monsterTable.bytes, monsterTable.length,
            balance.bytes, balance.length, self.mapData.bytes, self.mapData.length);
        uint32_t support = loaded ? z3_native_engine_initialize_fresh_combat(self.engine, true, 3) : Z3_COMBAT_MISSING_DATA;
        NSLog(@"Z3_COMBAT initialization=%u", support);
        if (support == Z3_COMBAT_READY && [self automationFlag:@"--preview-combat-contact"]) {
            for (UIImageView *view in self.placementViews) {
                z3_native_mob_combat_state_t mob = {0};
                z3_native_npc_snapshot_t actor = {0};
                if (view.tag > 0 && z3_native_engine_mob_combat_state(self.engine, (uint32_t)view.tag, &mob) &&
                    z3_native_engine_actor_snapshot(self.engine, (uint32_t)view.tag, &actor) && actor.visible && actor.x >= 16) {
                    uint32_t x = (uint32_t)floor(actor.x / 16) - 1;
                    uint32_t y = (uint32_t)floor(actor.y / 16);
                    if (z3_native_engine_set_scripted_spawn(self.engine, x, y, 1)) {
                        NSLog(@"Z3_COMBAT contact_fixture record=%ld player_cell=%u,%u target=%g,%g", (long)view.tag, x, y, actor.x, actor.y);
                        break;
                    }
                }
            }
        }
    }
    UIImage *portrait = [self uiSheetFrame:@"com_GameUI" frame:48];
    self.hudPortraitView.image = portrait;
    if (self.hudOverlayView.image == nil) {
        NSString *path = [[NSBundle mainBundle] pathForResource:@"com_GameUI" ofType:@"pzx" inDirectory:@"native-assets"];
        NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
        z3_native_pzf *layout = z3_native_pzx_layout_create(data.bytes, data.length);
        if (layout != NULL) {
            UIGraphicsBeginImageContextWithOptions(CGSizeMake(480.0, 38.0), NO, 1.0);
            for (uint32_t index = 0; index < z3_native_pzf_piece_count(layout, 57); index++) {
                z3_native_pzf_piece_t piece;
                if (z3_native_pzf_piece(layout, 57, index, &piece)) {
                    UIImage *image = [self uiSheetFrame:@"com_GameUI" frame:piece.image_index];
                    [image drawAtPoint:CGPointMake(140.0 + piece.dx, piece.dy)];
                }
            }
            self.hudOverlayView.image = UIGraphicsGetImageFromCurrentImageContext();
            UIGraphicsEndImageContext();
            z3_native_pzf_destroy(layout);
        }
    }
    if (self.quickslotBar.image == nil) {
        UIImage *slotFrame = [self uiSheetFrame:@"com_GameUI" frame:59];
        if (slotFrame != nil) {
            UIGraphicsImageRendererFormat *format = [UIGraphicsImageRendererFormat defaultFormat];
            format.scale = 1.0;
            format.opaque = NO;
            UIGraphicsImageRenderer *renderer = [[UIGraphicsImageRenderer alloc]
                initWithSize:CGSizeMake(480.0, 320.0) format:format];
            self.quickslotBar.image = [renderer imageWithActions:^(UIGraphicsImageRendererContext *context) {
                for (NSUInteger slot = 0; slot < 6; slot++) {
                    [slotFrame drawAtPoint:CGPointMake((480.0 - (5 * 40.0 + slotFrame.size.width)) * 0.5 + slot * 40.0, 285.0)];
                }
            }];
        }
    }
    self.skillButton.image = [self asset:@"ui_custom_skill"];
    self.statsButton.image = [self asset:@"ui_change"];
}

- (Z3WorldSprite *)placementSpriteNamed:(NSString *)name variant:(uint32_t)variant
                         animationEntry:(const z3_native_pza_entry_t *)animationEntry {
    [self prepareWorldCaches];
    NSString *key = [NSString stringWithFormat:@"pzx:%@:%u:%u:%d:%d", name, variant,
        animationEntry == NULL ? UINT32_MAX : animationEntry->image_index,
        animationEntry == NULL ? 0 : animationEntry->dx, animationEntry == NULL ? 0 : animationEntry->dy];
    Z3WorldSprite *cached = [self.worldSprites objectForKey:key];
    if (cached != nil) { return cached; }
    Z3WorldResource *resource = [self.worldResources objectForKey:name];
    if (resource == nil) {
        resource = [Z3WorldResource new];
        NSString *path = [[NSBundle mainBundle] pathForResource:name ofType:@"pzx" inDirectory:@"native-assets"];
        resource.data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
        resource.layout = z3_native_pzx_layout_create(resource.data.bytes, resource.data.length);
        resource.images = resource.layout == NULL ? @[] : [self pzxFramesForAsset:name];
        [self.worldResources setObject:resource forKey:name];
    }
    z3_native_pza_entry_t entry = {0};
    if (animationEntry != NULL) { entry = *animationEntry; }
    else if (!z3_native_pzx_action_entry(resource.data.bytes, resource.data.length, variant, &entry)) { return nil; }
    if (resource.layout == NULL) { return nil; }
    Z3WorldSprite *sprite = [self worldSpriteWithLayout:resource.layout images:resource.images frame:entry.image_index];
    sprite.origin = CGPointMake(sprite.bounds.origin.x + entry.dx, sprite.bounds.origin.y + entry.dy);
    [self.worldSprites setObject:sprite forKey:key];
    return sprite;
}

- (UIImage *)uiSheetFrame:(NSString *)sheet frame:(uint32_t)frameIndex {
    return [self uiSheetFrame:sheet frame:frameIndex palette:-1];
}

- (UIImage *)uiSheetFrame:(NSString *)sheet frame:(uint32_t)frameIndex palette:(NSInteger)palette {
    static NSMutableDictionary<NSString *, UIImage *> *cache = nil;
    if (cache == nil) {
        cache = [NSMutableDictionary dictionary];
    }
    NSString *key = [NSString stringWithFormat:@"%@#%u#%ld", sheet, frameIndex, (long)palette];
    UIImage *cached = cache[key];
    if (cached != nil) {
        return cached;
    }
    NSString *path = [[NSBundle mainBundle] pathForResource:[sheet lastPathComponent]
                                                     ofType:@"pzx"
                                                inDirectory:@"native-assets"];
    NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
    if (data == nil) {
        return nil;
    }
    uint32_t width = 0;
    uint32_t height = 0;
    if (!z3_native_pzx_frame_info(data.bytes, data.length, frameIndex, &width, &height)) {
        return nil;
    }
    UIImage *image = nil;
    if (palette >= 0) {
        NSString *palettePath = [[NSBundle mainBundle] pathForResource:[sheet lastPathComponent]
                                                               ofType:@"mpl"
                                                          inDirectory:@"native-assets"];
        NSData *paletteData = palettePath == nil ? nil : [NSData dataWithContentsOfFile:palettePath];
        if (paletteData == nil || (NSUInteger)palette > UINT32_MAX) { return nil; }
        size_t length = z3_native_pzx_palette_frame_rgba(data.bytes, data.length,
            paletteData.bytes, paletteData.length, (uint32_t)palette, frameIndex, NULL, 0);
        if (length == 0 || length != (size_t)width * height * 4) { return nil; }
        NSMutableData *rgba = [NSMutableData dataWithLength:length];
        if (z3_native_pzx_palette_frame_rgba(data.bytes, data.length,
            paletteData.bytes, paletteData.length, (uint32_t)palette, frameIndex,
            rgba.mutableBytes, rgba.length) != length) { return nil; }
        image = [self rgbaImageWithData:rgba width:width height:height];
    } else {
        size_t rgbaLength = z3_native_pzx_frame_rgba(data.bytes, data.length, frameIndex, NULL, 0);
        image = [self pzxImageFromData:data frame:frameIndex width:width height:height rgbaLength:rgbaLength];
    }
    if (image != nil) {
        cache[key] = image;
    }
    return image;
}

- (NSString *)soundAssetForID:(NSInteger)soundID {
    static const NSInteger soundIDs[] = {0,1,2,3,4,5,6,7,8,9,11,12,13,14,15,16,17,18,20,21,23,24,25,26,27,28,29,31,32,33,34,35,36,37,38,39,40,41,43,44,45,55,56,57,58,59,60,61,62,65,69,70,74,76,77,78,81,88,90,91,100,101,102,103,104,105,106,107,108,109,111,112,113,114,115,116};
    for (NSUInteger index = 0; index < sizeof(soundIDs) / sizeof(soundIDs[0]); index++) {
        if (soundIDs[index] == soundID) {
            return [NSString stringWithFormat:@"%03ld.%@", (long)soundID, soundID == 31 || soundID > 99 ? @"caf" : @"mp3"];
        }
    }
    return nil;
}

- (BOOL)triggerNativeSound:(NSInteger)soundID looping:(BOOL)looping {
    NSString *asset = [self soundAssetForID:soundID];
    if (asset == nil) { return NO; }
    if (looping ? !self.optionBGM : !self.optionSFX) { return NO; }
    if (looping && [self.nativeMusicID isEqualToNumber:@(soundID)]) { return YES; }
    NSString *path = [[NSBundle mainBundle] pathForResource:asset.stringByDeletingPathExtension
        ofType:asset.pathExtension inDirectory:@"native-assets"];
    if (path == nil) { return NO; }
#if TARGET_OS_SIMULATOR
    NSLog(@"Z3_SOUND id=%ld asset=%@ loop=%u muted=1", (long)soundID, asset, looping);
    if (looping) { self.nativeMusicID = @(soundID); }
    return YES;
#else
    if (self.nativeSoundPlayers == nil) { self.nativeSoundPlayers = [NSMutableDictionary dictionary]; }
    AVAudioPlayer *player = self.nativeSoundPlayers[@(soundID)];
    if (player == nil) {
        NSError *error = nil;
        player = [[AVAudioPlayer alloc] initWithContentsOfURL:[NSURL fileURLWithPath:path] error:&error];
        if (player == nil) { NSLog(@"Z3_SOUND load failed id=%ld error=%@", (long)soundID, error); return NO; }
        self.nativeSoundPlayers[@(soundID)] = player;
    }
    if (looping && self.nativeMusicID != nil) { [self.nativeSoundPlayers[self.nativeMusicID] stop]; }
    player.numberOfLoops = looping ? -1 : 0;
    player.currentTime = 0;
    BOOL started = [player play];
    if (started && looping) { self.nativeMusicID = @(soundID); }
    return started;
#endif
}

- (void)updateMapMusic {
    uint8_t soundID = 0;
    if (z3_native_gxl_field_copy(self.mapData.bytes, self.mapData.length, (uint32_t)self.mapIndex,
        31, 1, &soundID, 1) == 1) {
        [self triggerNativeSound:soundID looping:YES];
    }
}

- (void)rebuildPlacementViews {
    [self updateMapMusic];
    for (NSValue *value in self.npcAnimations.allValues) { z3_native_animation_destroy(value.pointerValue); }
    self.npcAnimations = [NSMutableDictionary dictionary];
    self.actorShadowFrames = [NSMutableDictionary dictionary];
    self.flyingActors = [NSMutableSet set];
    NSString *npcTablePath = [[NSBundle mainBundle] pathForResource:@"XlsNPC" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *npcTable = npcTablePath == nil ? nil : [NSData dataWithContentsOfFile:npcTablePath];
    NSString *shadowTablePath = [[NSBundle mainBundle] pathForResource:@"XlsChar" ofType:@"zt1" inDirectory:@"native-assets"];
    NSData *shadowTable = shadowTablePath == nil ? nil : [NSData dataWithContentsOfFile:shadowTablePath];
    for (UIImageView *view in self.placementViews) {
        [view removeFromSuperview];
    }
    self.placementViews = [NSMutableArray array];
    self.placementAnchors = [NSMutableArray array];
    self.placementOffsets = [NSMutableArray array];

    NSString *layoutName = [NSString stringWithFormat:@"map_%03lu", (unsigned long)self.mapIndex];
    NSData *layout = [self mapLayoutDataNamed:layoutName];
    if (layout == nil) {
        return;
    }

    for (uint32_t kind = 0; kind <= 1; kind++) {
        uint32_t count = kind == 0 ? z3_native_map_placement_count(layout.bytes, layout.length, kind) : z3_native_engine_npc_count(self.engine);
        for (uint32_t i = 0; i < count; i++) {
            z3_native_map_placement_t placement = {0};
            z3_native_npc_snapshot_t character = {0};
            if (kind == 0) {
                if (!z3_native_map_placement_at(layout.bytes, layout.length, kind, i, &placement)) { continue; }
            } else {
                if (!z3_native_engine_actor_snapshot(self.engine, i + 1, &character)) { continue; }
                self.actorShadowFrames[@(i + 1)] = @(z3_native_engine_actor_shadow_frame(self.engine, i + 1, shadowTable.bytes, shadowTable.length));
                if (z3_native_engine_actor_is_flying(self.engine, i + 1, npcTable.bytes, npcTable.length)) { [self.flyingActors addObject:@(i + 1)]; }
                placement.sprite_id = character.sprite_id;
                placement.x = character.x;
                placement.y = character.y;
            }
            NSString *name = [NSString stringWithFormat:@"%@_%03u", kind == 0 ? @"obj" : @"char", placement.sprite_id];
            CGPoint origin = CGPointZero;
            Z3WorldSprite *sprite = [self placementSpriteNamed:name
                variant:kind == 0 ? placement.variant : character.direction animationEntry:NULL];
            origin = sprite.origin;
            if (kind == 1) {
                origin.y -= character.height;
            }
            if (sprite.pieces.count == 0 && kind == 0) {
                continue;
            }
            UIImageView *view = [UIImageView new];
            if (sprite != nil) { [self.worldViewSprites setObject:sprite forKey:view]; }
            view.layer.opacity = 0;
            view.layer.magnificationFilter = kCAFilterNearest;
            view.tag = kind == 1 ? i + 1 : 0;
            if (kind == 1) {
                NSString *path = [[NSBundle mainBundle] pathForResource:name ofType:@"pzx" inDirectory:@"native-assets"];
                NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
                z3_native_animation *animation = z3_native_pzx_animation_create(data.bytes, data.length, 35);
                z3_native_map_character_state_t state = {0};
                BOOL monster = z3_native_map_character_state(layout.bytes, layout.length, i, &state) && state.category == 0;
                if (monster && !z3_native_engine_load_mob_animation(self.engine, character.sprite_id, data.bytes, data.length)) {
                    NSLog(@"Z3_COMBAT animation unavailable sprite=%u", character.sprite_id);
                }
                if (animation != NULL) { self.npcAnimations[@(view.tag)] = [NSValue valueWithPointer:animation]; }
            }
            view.hidden = YES;
            [self.gameMapView.superview addSubview:view];
            [self.placementViews addObject:view];
            CGPoint anchor = kind == 0
                ? CGPointMake(placement.x - 8 + placement.anchor_x, placement.y - 9 + placement.anchor_y)
                : CGPointMake(placement.x, placement.y);
            [self.placementAnchors addObject:[NSValue valueWithCGPoint:anchor]];
            [self.placementOffsets addObject:[NSValue valueWithCGPoint:origin]];
        }
    }
}

- (NSData *)entryScriptForCurrentMap:(BOOL)firstVisit {
    for (NSUInteger variant = firstVisit ? 2 : 1; variant > 0; variant--) {
        NSString *name = [NSString stringWithFormat:@"script_map_%03lu_%03lu",
                          (unsigned long)self.mapIndex, (unsigned long)variant];
        NSString *path = [[NSBundle mainBundle] pathForResource:name ofType:@"zt1" inDirectory:@"native-assets"];
        NSData *data = path == nil ? nil : [NSData dataWithContentsOfFile:path];
        if (data.length > 0) {
            return data;
        }
    }
    return nil;
}

- (void)applyAuthenticSpawnForCurrentMap {
    if (self.engine == NULL || !self.engineMapLoaded) {
        return;
    }
    NSData *data = [self entryScriptForCurrentMap:[self.gameStartMode isEqualToString:@"NEW GAME"]];
    if (data.length > 0) {
        z3_native_engine_load_map_script_spawn(self.engine, data.bytes, data.length);
    }
}

- (void)checkRoomExit {
    if ([self scriptInputBlocked] || self.pendingMapQuest != 0 || self.pendingTurnInQuest != 0) { return; }
    uint32_t exitIndex = 0;
    uint16_t destination = 0;
    if (!z3_native_engine_player_exit(self.engine, &exitIndex, &destination)) { return; }
    if (z3_native_quests_map_gate(self.questSession, self.mapData.bytes, self.mapData.length, destination) != 0) { return; }
    uint8_t type = 0;
    if (z3_native_gxl_field_copy(self.mapData.bytes, self.mapData.length, destination, 30, 1, &type, 1) != 1 || type >= 3) { return; }
    NSData *layout = [self mapLayoutDataNamed:[NSString stringWithFormat:@"map_%03u", destination]];
    if (layout.length == 0) { return; }
    NSUInteger previousMap = self.mapIndex;
    UIImage *previousBack = self.terrainBackImage;
    self.mapIndex = destination;
    [self loadMobAnimationsForEngine:self.engine layout:layout];
    UIImage *image = [self mapImageFromAssets];
    if (image == nil || !z3_native_engine_load_exit(self.engine, exitIndex, layout.bytes, layout.length, destination)) {
        self.mapIndex = previousMap;
        self.terrainBackImage = previousBack;
        return;
    }
    [self releaseGameplayTouches];
    self.mapImage = image;
    self.engineMapLoaded = YES;
    self.restoringEngine = YES;
    self.gameStartMode = @"TRAVEL";
    [self showGameplay];
}

- (void)drainEngineEvents {
    if (self.engine == NULL) {
        return;
    }
    z3_native_engine_event_t event;
    while (z3_native_engine_pop_event(self.engine, &event)) {
        if (event.kind == 0) {
            self.playerEffectFrame = 0;
            self.playerEffectTime = 0.0;
        }
    }
}

- (void)scheduleSimulationAt:(uint64_t)deadline {
    [self.simulationTimer invalidate];
    NSTimeInterval delay = MAX(0.0001, (double)deadline / 1000.0 - CACurrentMediaTime());
    __weak typeof(self) weakSelf = self;
    self.simulationTimer = [NSTimer timerWithTimeInterval:delay repeats:NO block:^(NSTimer *timer) {
        [weakSelf simulationTimerFired:timer];
    }];
    self.simulationTimer.tolerance = 0;
    [[NSRunLoop mainRunLoop] addTimer:self.simulationTimer forMode:NSRunLoopCommonModes];
}

- (void)startSimulationTimer {
    [self.simulationTimer invalidate];
    z3_native_scheduler_destroy(self.simulationScheduler);
    uint64_t deadline = (uint64_t)(CACurrentMediaTime() * 1000.0) + Z3BenchmarkUpdateMilliseconds;
    self.simulationScheduler = z3_native_scheduler_create(deadline);
    self.simulationMetricCount = 0;
    self.simulationMetricStart = 0;
    self.simulationMetricWork = 0;
    self.simulationMetricLast = 0;
    self.simulationMetricMaximumGap = 0;
    [self scheduleSimulationAt:deadline];
}

- (void)resumeSimulation:(NSNotification *)notification {
    (void)notification;
    self.lastTickTime = CACurrentMediaTime();
    [self startSimulationTimer];
}

- (void)simulationTimerFired:(NSTimer *)timer {
    if (timer != self.simulationTimer || self.simulationScheduler == NULL) { return; }
    uint64_t now = (uint64_t)(CACurrentMediaTime() * 1000.0);
    if (!z3_native_scheduler_begin(self.simulationScheduler, now)) {
        [self scheduleSimulationAt:now + 1];
        return;
    }
    CFTimeInterval started = CACurrentMediaTime();
    [self runOriginalUpdate];
    CFTimeInterval finished = CACurrentMediaTime();
    if (self.frameMetricsEnabled && self.screen == ZenoniaNativeScreenGameplay) {
        if (self.simulationMetricStart == 0) { self.simulationMetricStart = started; }
        if (self.simulationMetricLast > 0) {
            self.simulationMetricMaximumGap = MAX(self.simulationMetricMaximumGap, started - self.simulationMetricLast);
        }
        self.simulationMetricLast = started;
        self.simulationMetricCount += 1;
        self.simulationMetricWork += finished - started;
        CFTimeInterval elapsed = finished - self.simulationMetricStart;
        if (elapsed >= 5.0) {
            NSLog(@"Z3_SIM_METRICS updates_per_second=%.2f mean_work_ms=%.3f max_gap_ms=%.3f updates=%lu",
                self.simulationMetricCount / elapsed, self.simulationMetricWork * 1000.0 / self.simulationMetricCount,
                self.simulationMetricMaximumGap * 1000.0, (unsigned long)self.simulationMetricCount);
            self.simulationMetricCount = 0;
            self.simulationMetricStart = finished;
            self.simulationMetricWork = 0;
            self.simulationMetricMaximumGap = 0;
        }
    }
    uint64_t deadline = 0;
    if (z3_native_scheduler_finish(self.simulationScheduler, (uint64_t)(CACurrentMediaTime() * 1000.0),
        Z3BenchmarkUpdateMilliseconds, &deadline)) {
        [self scheduleSimulationAt:deadline];
    }
}

- (void)runOriginalUpdate {
    z3_native_title_presentation_update(self.titlePresentation);
    if (self.titleRewardView != nil && !self.titleRewardView.hidden) { return; }
    if (!self.previewTitleShown && self.screen == ZenoniaNativeScreenGameplay && ![self scriptInputBlocked] &&
        [[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
        [self automationFlag:@"--preview-quest-missing-end"]) {
        self.previewTitleShown = [self startQuestScript:78 phase:3];
        if (self.previewTitleShown) { NSLog(@"Z3_QUEST missing_end_preview=78"); return; }
    }
    if (!self.previewTitleShown && self.screen == ZenoniaNativeScreenGameplay && ![self scriptInputBlocked] &&
        [[NSBundle mainBundle].bundleIdentifier hasPrefix:@"com.bryce.zenonia3native"] && [self automationFlag:@"--preview-title-reward"]) {
        if ([self automationFlag:@"--preview-title-condition"]) {
            self.previewTitleShown = [self dispatchTitleCondition:0 target:5];
        } else {
            self.previewTitleShown = [self presentTitleRewardItem:724];
        }
        if (self.previewTitleShown) {
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.0 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
                NSLog(@"Z3_TITLE_POPUP preview_dismiss lockout=%u", z3_native_title_presentation_lockout(self.titlePresentation));
                [self dismissTitleReward];
            });
            return;
        }
    }
    CFTimeInterval now = CACurrentMediaTime();
    float seconds = Z3BenchmarkUpdateMilliseconds / 1000.0f;
    if (self.screen == ZenoniaNativeScreenBootLogo && now - self.startedAt >= 1.2) {
        [self showTitle];
        BOOL mapOverridePresent =
            [[NSUserDefaults standardUserDefaults] objectForKey:@"ZenoniaMap"] != nil;
        if ([self automationFlag:@"--auto-menu"] || mapOverridePresent) {
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.4 * NSEC_PER_SEC)),
                           dispatch_get_main_queue(), ^{
                if (self.screen == ZenoniaNativeScreenTitle) {
                    [self showMenu];
                    if (mapOverridePresent) {
                        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,
                                                   (int64_t)(0.4 * NSEC_PER_SEC)),
                                       dispatch_get_main_queue(), ^{
                            if (self.screen == ZenoniaNativeScreenMenu) {
                                [self beginNewGame];
                                [self startNewGameWithClass:self.pendingClass];
                            }
                        });
                    }
                }
            });
        }
    }
    if (self.screen == ZenoniaNativeScreenIntro) {
        BOOL scriptDone = self.scriptVm == NULL;
        if (self.scriptVm != NULL) {
            uint32_t programCounter = 0;
            scriptDone = z3_native_script_vm_step(self.scriptVm,
                                                  seconds,
                                                  &programCounter);
        }
        self.introElapsed += seconds;
        self.introEventTime += seconds;
        while (self.introEventTime >= 0.24 && self.introEventIndex < self.introEventCount) {
            self.introEventTime -= 0.24;
            self.introEventIndex += 1;
        }
        [self updateIntroPresentation];
        if (self.introEventIndex >= self.introEventCount &&
            scriptDone &&
            now - self.startedAt >= 2.0) {
            [self finishIntro];
        }
    }
    if (self.screen == ZenoniaNativeScreenGameplay) {
        [self processPendingMobQuestAction];
        if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
            [self automationFlag:@"--preview-regret"] && self.previewReturnHomeReady && self.mapIndex == 1 && !self.previewRegretTalkStarted && ![self scriptInputBlocked]) {
            self.previewRegretTalkStarted = YES;
            if (z3_native_engine_set_scripted_spawn(self.engine, 34, 18, 0)) { [self triggerAttack]; }
        }
        if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
            ([self automationFlag:@"--preview-exit-walk"] || ([self automationFlag:@"--preview-return-home"] && self.previewReturnHomeReady)) && !self.previewExitWalkStarted && ![self scriptInputBlocked] && self.mapIndex == 2) {
            self.previewExitWalkStarted = YES;
            if (z3_native_engine_set_scripted_spawn(self.engine, 2, 30, 3)) {
                [self applyMovementVectorX:-1 y:0];
            }
        }
        if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
            [self automationFlag:@"--preview-npc-talk"] && !self.previewNPCTalkStarted && ![self scriptInputBlocked]) {
            self.previewNPCTalkStarted = YES;
            [self startNPCQuestDialogue:68];
        }
        if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
            [self automationFlag:@"--preview-first-quest"] && self.previewQuestAccepted && self.mapIndex == 2 && !self.previewNPCTalkStarted && ![self scriptInputBlocked]) {
            self.previewNPCTalkStarted = YES;
            z3_native_engine_set_scripted_spawn(self.engine, 38, 11, 0);
        }
        if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
            [self automationFlag:@"--preview-movement"] && !self.previewMovementFinished && ![self scriptInputBlocked]) {
            if (self.previewMovementStarted == 0) {
                self.previewMovementStarted = now;
                self.previewMovementStage = -1;
            }
            NSInteger stage = (NSInteger)((now - self.previewMovementStarted) / 1.0);
            if (stage != self.previewMovementStage) {
                self.previewMovementStage = stage;
                if (stage >= 20) {
                    [self stopMovement];
                    self.previewMovementFinished = YES;
                    NSLog(@"Z3_PREVIEW_MOVEMENT finished");
                } else {
                    const CGFloat vectors[4][2] = {{1, 0}, {0, 1}, {-1, 0}, {0, -1}};
                    NSInteger direction = (stage / 2) % 4;
                    [self applyMovementVectorX:vectors[direction][0] y:vectors[direction][1]];
                    if (stage >= 10) { [self triggerAttack]; }
                    NSLog(@"Z3_PREVIEW_MOVEMENT stage=%ld attack=%d", (long)stage, stage >= 10);
                }
            }
        }
        if ([[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
            [self automationFlag:@"--preview-attack-sequence"] && self.previewAttackUpdate < 320 && ![self scriptInputBlocked]) {
            NSUInteger update = self.previewAttackUpdate++;
            if (update == 0) { z3_native_engine_seed_gameplay_rng(self.engine, 0); }
            NSUInteger phase = update % 80;
            if (phase == 0) {
                z3_native_engine_snapshot_t state = {0};
                if (z3_native_engine_snapshot(self.engine, &state)) {
                    z3_native_engine_set_scripted_spawn(self.engine, (uint32_t)(state.player_x / 16),
                        (uint32_t)(state.player_y / 16), (uint32_t)(update / 80));
                    NSLog(@"Z3_PREVIEW_ATTACK direction=%lu", (unsigned long)(update / 80));
                }
            }
            if (phase < 48 && phase % 4 == 0) { [self triggerAttack]; }
            if (update == 319) { NSLog(@"Z3_PREVIEW_ATTACK finished"); }
        }
        const z3_native_u32 tickMilliseconds = Z3BenchmarkUpdateMilliseconds;
        if (self.engine == NULL || !self.engineMapLoaded) { z3_native_game_tick(self.gameState, seconds); }
        if (self.engine != NULL) {
            float targetX = 0, targetY = 0;
            uint8_t questStates[140];
            if (z3_native_quests_states(self.questSession, questStates, sizeof(questStates))) {
                z3_native_engine_set_fairy_quest_state(self.engine, (int8_t)questStates[6]);
            }
            if (z3_native_engine_camera_position(self.engine, &targetX, &targetY)) {
                CGSize mapPixels = self.mapImage != nil ? self.mapImage.size : CGSizeMake(480, 320);
                float x = MAX(0, MIN(targetX - 240, mapPixels.width - 480));
                float y = MAX(0, MIN(targetY - 160 + 1, mapPixels.height + 1 - 320));
                z3_native_engine_set_combat_viewport(self.engine, x, y, 480, 320);
            }
            z3_native_engine_tick_original_update(self.engine, tickMilliseconds);
            self.surfaceEffectUpdate++;
            [self collectCombatPresentationEvents];
            [self advanceCombatHitLines];
            [self drainEngineEvents];
            [self checkRoomExit];
        }
        z3_native_animation_advance(self.playerAnimation, tickMilliseconds);
        for (NSValue *value in self.npcAnimations.allValues) { z3_native_animation_advance(value.pointerValue, tickMilliseconds); }
        self.playerEffectTime += seconds;
        while (self.playerEffectTime >= 0.02) {
            self.playerEffectTime -= 0.02;
            self.playerEffectFrame += 1;
        }
        if (!self.logicalDrawPending) {
            [self latchScreenEffects];
            self.logicalDrawPending = YES;
            self.logicalDrawPause = self.dialoguePause;
            self.logicalDrawPC = z3_native_script_player_program_counter(self.dialoguePlayer);
            self.logicalDrawMap = self.mapIndex;
        }
        [self advanceWorldWeatherAtCamera:[self gameplayCamera]];
        [self updateGameplayFrame];
        [self completeLogicalDraw];
    }
}

- (void)completeLogicalDraw {
    if (!self.logicalDrawPending || !self.worldFrameRendered) { return; }
    uint32_t scriptPauseAtTick = self.logicalDrawPause;
    BOOL sameScript = self.logicalDrawMap == self.mapIndex && self.dialoguePause == scriptPauseAtTick &&
        self.logicalDrawPC == z3_native_script_player_program_counter(self.dialoguePlayer);
    self.logicalDrawPending = NO;
    z3_native_screen_effects_t current = {0};
    if (z3_native_engine_screen_effects(self.engine, &current) &&
        current.transition_mode == self.screenEffects.transition_mode &&
        current.transition_color == self.screenEffects.transition_color &&
        current.transition_phase == self.screenEffects.transition_phase) {
        z3_native_engine_transition_rendered(self.engine);
    }
    if (!sameScript) { return; }
    CFTimeInterval now = CACurrentMediaTime();
    switch (scriptPauseAtTick) {
        case 1:
            [self updateDialogueReveal];
            break;
        case 2:
            if (self.dialogueWaitUpdates > 0) {
                self.dialogueWaitUpdates -= 1;
            } else {
                [self advanceScriptDialogue];
            }
            break;
        case 5:
            if (self.dialogueMovementActor == z3_native_engine_scripted_walk_actor(self.engine) && ![self automationFlag:@"--demo-dialogue"]) {
                uint32_t movement = z3_native_engine_scripted_walk_status(self.engine);
                if (movement == 2 || movement == 3) { [self advanceScriptDialogue]; }
            }
            break;
        case 6:
            if (z3_native_engine_group_walk_status(self.engine) == 2) {
                self.previewGroupFinished = YES;
                [self advanceScriptDialogue];
            }
            break;
        case 8: {
            z3_native_screen_effects_t current = {0};
            if (z3_native_engine_screen_effects(self.engine, &current) && !current.transition_busy) {
                [self advanceScriptDialogue];
            }
            break;
        }
        default:
            break;
    }

    if (scriptPauseAtTick == 1 &&
        [[NSBundle mainBundle].bundleIdentifier isEqualToString:@"com.bryce.zenonia3native.questpreview"] &&
        (([self automationFlag:@"--preview-story-map"] && (self.mapIndex != self.previewStoryStopMap || z3_native_script_player_program_counter(self.dialoguePlayer) < self.previewStoryStopPC)) || ([self automationFlag:@"--preview-regret"] && !self.previewRegretClaimed) || ([self automationFlag:@"--preview-return-home"] && !self.previewReturnHomeReady) || ([self automationFlag:@"--preview-complete-quest"] && !self.previewQuestClaimed) || ([self automationFlag:@"--preview-group"] && !self.previewGroupFinished) || [self automationFlag:@"--preview-offer"] || ([self automationFlag:@"--preview-accept"] && !self.previewQuestAccepted)) &&
        (!self.showingQuestOffer || [self automationFlag:@"--preview-accept"]) &&
        !(self.showingQuestCompletion && [self automationFlag:@"--preview-reward-panel"]) &&
        self.dialoguePause == 1 && now >= self.previewDialogueNextTap) {
        self.previewDialogueNextTap = now + 0.5;
        [self handleDialogueTap];
    }
}

- (void)tick:(CADisplayLink *)displayLink {
    (void)displayLink;
    CFTimeInterval now = CACurrentMediaTime();
    double frameGap = now - self.lastTickTime;
    self.lastTickTime = now;
    if (self.screen == ZenoniaNativeScreenGameplay) {
        [self updateGameplayFrame];
        if (self.frameMetricsEnabled) {
            self.frameMetricsCount += 1;
            self.frameMetricsElapsed += frameGap;
            self.frameMetricsWork += CACurrentMediaTime() - now;
            self.frameMetricsMaximumGap = MAX(self.frameMetricsMaximumGap, frameGap);
            self.frameMetricsOver25ms += frameGap > 0.025;
            self.frameMetricsOver50ms += frameGap > 0.050;
            self.frameMetricsOver100ms += frameGap > 0.100;
            if (self.frameMetricsElapsed >= 5.0) {
                NSLog(@"Z3_FRAME_METRICS callbacks_per_second=%.2f mean_work_ms=%.3f max_gap_ms=%.3f frames=%lu over25ms=%lu over50ms=%lu over100ms=%lu",
                      self.frameMetricsCount / self.frameMetricsElapsed,
                      self.frameMetricsWork * 1000.0 / self.frameMetricsCount,
                      self.frameMetricsMaximumGap * 1000.0,
                      (unsigned long)self.frameMetricsCount,
                      (unsigned long)self.frameMetricsOver25ms,
                      (unsigned long)self.frameMetricsOver50ms,
                      (unsigned long)self.frameMetricsOver100ms);
                self.frameMetricsCount = 0;
                self.frameMetricsElapsed = 0.0;
                self.frameMetricsWork = 0.0;
                self.frameMetricsMaximumGap = 0.0;
                self.frameMetricsOver25ms = 0;
                self.frameMetricsOver50ms = 0;
                self.frameMetricsOver100ms = 0;
            }
        }    }
}


- (void)handleTap:(UITapGestureRecognizer *)gesture {
    if (gesture.state != UIGestureRecognizerStateEnded) {
        return;
    }
    if (self.screen == ZenoniaNativeScreenTitle) {
        [self showMenu];
    } else if (self.screen == ZenoniaNativeScreenBootLogo) {
        if (CACurrentMediaTime() - self.startedAt >= 0.3) {
            [self showTitle];
        }
    } else if (self.screen == ZenoniaNativeScreenIntro) {
        [self finishIntro];
    }
}

- (void)applyMovementVectorX:(CGFloat)x y:(CGFloat)y atTime:(NSTimeInterval)time {
    if (!isfinite(time) || time < 0) { return; }
    z3_native_game_set_input(self.gameState, (float)x, (float)y);
    z3_native_engine_direction_input_at(self.engine, (float)x, (float)y, (uint64_t)floor(time * 1000.0));
}

- (void)applyMovementVectorX:(CGFloat)x y:(CGFloat)y {
    [self applyMovementVectorX:x y:y atTime:CACurrentMediaTime()];
}

- (void)stopMovement {
    self.movementTouch = nil;
    z3_native_game_set_input(self.gameState, 0, 0);
    z3_native_engine_cancel_direction_input(self.engine);
}

- (void)releaseGameplayTouches {
    z3_native_engine_attack_input_at(self.engine, false, (uint64_t)floor(CACurrentMediaTime() * 1000.0));
    self.attackTouch = nil;
    [self stopMovement];
}

- (void)updateMovementForTouch:(UITouch *)touch {
    [self updateMovementForTouch:touch restoring:NO];
}

- (void)updateMovementForTouch:(UITouch *)touch restoring:(BOOL)restoring {
    CGRect dpad = self.gameDpadView.frame;
    if (CGRectGetWidth(dpad) <= 0.0 || CGRectGetHeight(dpad) <= 0.0) {
        [self applyMovementVectorX:0.0 y:0.0];
        return;
    }
    CGPoint point = [touch locationInView:self.contentView];
    NSInteger dx = (NSInteger)(point.x - CGRectGetMinX(dpad)) - (NSInteger)(CGRectGetWidth(dpad) * 0.5);
    NSInteger dy = (NSInteger)(point.y - CGRectGetMinY(dpad)) - (NSInteger)(CGRectGetHeight(dpad) * 0.5);
    CGFloat x = 0;
    CGFloat y = 0;
    if (dx > dy) {
        if (dx <= -dy) { y = -1; }
        else { x = 1; }
    } else {
        if (dy >= -dx) { y = 1; }
        else { x = -1; }
    }
    if (restoring) {
        z3_native_game_set_input(self.gameState, (float)x, (float)y);
        z3_native_engine_restore_direction_input_at(self.engine, (float)x, (float)y, (uint64_t)floor(CACurrentMediaTime() * 1000.0));
    } else {
        [self applyMovementVectorX:x y:y atTime:touch.timestamp];
    }
}

- (void)triggerAttack {
    if (self.screen != ZenoniaNativeScreenGameplay || [self scriptInputBlocked]) { return; }
    uint16_t npcID = 0;
    if (z3_native_engine_facing_npc_base_cell(self.engine, UINT8_MAX, &npcID) && [self startNPCQuestDialogue:npcID]) { return; }
    z3_native_game_attack(self.gameState);
    if (self.engine != NULL) {
        uint8_t type = UINT8_MAX;
        BOOL known = z3_native_gxl_field_copy(self.mapData.bytes, self.mapData.length,
            (uint32_t)self.mapIndex, 30, 1, &type, 1) == 1;
        z3_native_engine_set_ordinary_attack_context(self.engine,
            known && type != 0 && type != 3 && type != 7, YES, YES);
        NSTimeInterval time = self.attackTouch != nil ? self.attackTouch.timestamp : CACurrentMediaTime();
        z3_native_engine_attack_input_at(self.engine, true, (uint64_t)floor(time * 1000.0));
        if (self.attackTouch == nil) { z3_native_engine_attack_input_at(self.engine, false, (uint64_t)floor(time * 1000.0)); }
    }
    self.playerEffectFrame = 0;
    self.playerEffectTime = 0.0;
}

- (void)contentTouchesBegan:(NSSet<UITouch *> *)touches {
    if (self.titleRewardView != nil && !self.titleRewardView.hidden) {
        CGPoint point = [touches.anyObject locationInView:self.contentView];
        CGFloat scale = CGRectGetWidth(self.contentView.bounds) / 480.0;
        if (CGRectContainsPoint(CGRectMake(197, 182, 85, 20), CGPointMake(point.x / scale, point.y / scale))) { [self dismissTitleReward]; }
        return;
    }
    if (self.screen != ZenoniaNativeScreenGameplay) {
        return;
    }
    if (self.dialoguePause == 1) {
        if (self.showingQuestOffer || self.showingQuestCompletion) {
            UITouch *touch = touches.anyObject;
            CGPoint point = [touch locationInView:self.contentView];
            CGFloat scale = CGRectGetWidth(self.contentView.bounds) / 480.0;
            point = CGPointMake(point.x / scale, point.y / scale);
            BOOL choice = [self questModalHasChoice];
            if (choice && CGRectContainsPoint(CGRectMake(257, 225, 85, 20), point)) {
                if (z3_native_quests_respond_to_offer(self.questSession, self.pendingMapQuest, 1) == 2) {
                    self.pendingMapQuest = 0;
                    self.showingQuestOffer = NO;
                    [self startScriptDialogue];
                }
            } else if (CGRectContainsPoint(CGRectMake(choice ? 142 : 197, 225, 85, 20), point)) {
                [self handleDialogueTap];
            }
        } else {
            [self handleDialogueTap];
        }
        return;
    }
    if ([self scriptInputBlocked]) { return; }
    for (UITouch *touch in touches) {
        if (self.screen != ZenoniaNativeScreenGameplay || [self scriptInputBlocked]) { return; }
        CGPoint point = [touch locationInView:self.contentView];
        if (CGRectContainsPoint(self.gameMenuView.frame, point)) {
            [self showMenu];
            return;
        }
        if (self.movementTouch == nil &&
            CGRectContainsPoint(self.gameDpadView.frame, point)) {
            self.movementTouch = touch;
            [self updateMovementForTouch:touch];
            continue;
        }
        if (self.attackTouch == nil &&
            CGRectContainsPoint(self.gameAttackView.frame, point)) {
            self.attackTouch = touch;
            [self triggerAttack];
        }
    }
}

- (void)contentTouchesMoved:(NSSet<UITouch *> *)touches {
    if (self.screen != ZenoniaNativeScreenGameplay || [self scriptInputBlocked]) {
        return;
    }
    if (self.movementTouch != nil && [touches containsObject:self.movementTouch]) {
        [self updateMovementForTouch:self.movementTouch];
    }
}

- (void)contentTouchesEnded:(NSSet<UITouch *> *)touches {
    if (self.movementTouch != nil && [touches containsObject:self.movementTouch]) {
        NSTimeInterval time = self.movementTouch.timestamp;
        self.movementTouch = nil;
        [self applyMovementVectorX:0 y:0 atTime:time];
    }
    if (self.attackTouch != nil && [touches containsObject:self.attackTouch]) {
        z3_native_engine_attack_input_at(self.engine, false, (uint64_t)floor(self.attackTouch.timestamp * 1000.0));
        self.attackTouch = nil;
        if (self.movementTouch != nil && self.screen == ZenoniaNativeScreenGameplay && ![self scriptInputBlocked]) {
            [self updateMovementForTouch:self.movementTouch restoring:YES];
        }
    }
}

- (void)contentTouchesCancelled:(NSSet<UITouch *> *)touches {
    [self contentTouchesEnded:touches];
}

@end
