// The WidgetKit extension RoveActivity.appex: Rove's Live Activity on the
// Lock Screen and in the Dynamic Island. Its executable's entry point is
// Foundation's `NSExtensionMain` (linked with `-e _NSExtensionMain`), and
// WidgetKit finds the bundle below by its `@main`.
import ActivityKit
import SwiftUI
import WidgetKit

/// The extension's widgets: the one Live Activity.
@main
struct RoveActivityBundle: WidgetBundle {
	var body: some Widget {
		RoveLiveActivity()
	}
}

extension ActivityScene {
	/// The scene of an activity as the system hands it to a view, its text
	/// opened with what the app stored for the activity's grant.
	init(_ context: ActivityViewContext<RoveActivityAttributes>) {
		let grant = context.attributes.grant
		self.init(state: context.state, grant: grant, isStale: context.isStale, key: RoveActivityText.stored(grant: grant))
	}
}

/// What a host's agents are doing, for `RoveActivityAttributes`.
struct RoveLiveActivity: Widget {
	var body: some WidgetConfiguration {
		ActivityConfiguration(for: RoveActivityAttributes.self) { context in
			LockScreenView(scene: ActivityScene(context))
		} dynamicIsland: { context in
			let scene = ActivityScene(context)
			return DynamicIsland {
				DynamicIslandExpandedRegion(.leading) {
					IslandExpandedLeading(scene: scene)
				}
				DynamicIslandExpandedRegion(.trailing) {
					IslandExpandedTrailing(scene: scene)
				}
				DynamicIslandExpandedRegion(.bottom) {
					IslandExpandedBottom(scene: scene)
				}
			} compactLeading: {
				IslandCompactLeading(scene: scene)
			} compactTrailing: {
				IslandCompactTrailing(scene: scene)
			} minimal: {
				IslandMinimal(scene: scene)
			}
			.keylineTint(scene.isStale ? .gray : RovePalette(.dark).tone(scene.phase))
		}
	}
}
