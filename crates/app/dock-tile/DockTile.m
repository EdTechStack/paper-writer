// Dock tile plug-in (Issue 6c): shows the chosen app icon in the Dock while Paper Writer is closed.
// The app mirrors Settings › General › App icon into its user defaults (key "AppIcon") and posts
// "io.github.edtechstack.paperwriter.AppIconChanged" (crates/app/src/app_icon.rs). "automatic" (or nothing yet)
// follows Light/Dark Mode, like the running app.
#import <AppKit/AppKit.h>

static NSString *const kApp = @"io.github.edtechstack.paperwriter";
static NSString *const kChanged = @"io.github.edtechstack.paperwriter.AppIconChanged";

@interface TWDockTilePlugIn : NSObject <NSDockTilePlugIn>
@property(strong) NSDockTile *tile;
@end

@implementation TWDockTilePlugIn

- (void)setDockTile:(NSDockTile *)dockTile {
    NSDistributedNotificationCenter *center = [NSDistributedNotificationCenter defaultCenter];
    [center removeObserver:self];
    self.tile = dockTile;
    if (dockTile == nil) return;
    [center addObserver:self selector:@selector(update) name:kChanged object:nil];
    [center addObserver:self selector:@selector(update) name:@"AppleInterfaceThemeChangedNotification" object:nil];
    [self update];
}

- (void)update {
    CFPreferencesAppSynchronize((__bridge CFStringRef)kApp);
    id value = CFBridgingRelease(CFPreferencesCopyAppValue(CFSTR("AppIcon"), (__bridge CFStringRef)kApp));
    NSArray *known = @[ @"white", @"dark", @"ink", @"hyperlink", @"graphite", @"vellum" ];
    if (![value isKindOfClass:[NSString class]] || ![known containsObject:value]) {
        CFPreferencesAppSynchronize(kCFPreferencesAnyApplication);
        id style = CFBridgingRelease(CFPreferencesCopyAppValue(CFSTR("AppleInterfaceStyle"), kCFPreferencesAnyApplication));
        value = [style isKindOfClass:[NSString class]] && [style isEqualToString:@"Dark"] ? @"dark" : @"white";
    }
    // …/Paper Writer.app/Contents/PlugIns/<this>.docktileplugin → Contents/Resources/AppIcons/<id>.png
    NSURL *contents = [[[NSBundle bundleForClass:[self class]] bundleURL] URLByDeletingLastPathComponent]
                          .URLByDeletingLastPathComponent;
    NSURL *url = [contents URLByAppendingPathComponent:[NSString stringWithFormat:@"Resources/AppIcons/%@.png", value]];
    NSImage *image = [[NSImage alloc] initWithContentsOfURL:url];
    self.tile.contentView = image ? [NSImageView imageViewWithImage:image] : nil;
    [self.tile display];
}

@end
