import ActivityKit
import SwiftUI
import WidgetKit

@main
struct TransferWidget: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: TransferAttributes.self) { context in
            ProgressView(value: Double(context.state.percent), total: 100) {
                Text(context.attributes.title)
            } currentValueLabel: {
                Text("\(context.state.percent) of 100 photos")
            }
            .padding()
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Text(context.attributes.title)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Text("\(context.state.percent)%")
                }
                DynamicIslandExpandedRegion(.bottom) {
                    ProgressView(value: Double(context.state.percent), total: 100)
                }
            } compactLeading: {
                Image(systemName: "photo")
            } compactTrailing: {
                Text("\(context.state.percent)%")
            } minimal: {
                Image(systemName: "photo")
            }
        }
    }
}
