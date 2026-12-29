import ActivityKit
import SwiftUI
import WidgetKit

struct TripWidget: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: LineStatus.self) { context in
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Label("Line \(context.attributes.line)", systemImage: "tram.fill")
                    Spacer()
                    Text(context.attributes.destination)
                }
                .font(.headline)
                ProgressView(value: Double(context.state.progress), total: 100)
                    .tint(.primary)
                Text(context.isStale ? "Last update: \(context.state.stop)" : context.state.stop)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            .padding()
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Label(context.attributes.line, systemImage: "tram.fill")
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Text(context.attributes.destination)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    ProgressView(value: Double(context.state.progress), total: 100) {
                        Text(context.isStale ? "Last update: \(context.state.stop)" : context.state.stop)
                    }
                }
            } compactLeading: {
                Image(systemName: "tram.fill")
            } compactTrailing: {
                Text(context.attributes.line)
            } minimal: {
                Image(systemName: "tram.fill")
            }
        }
    }
}
