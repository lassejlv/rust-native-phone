import SwiftUI
import WidgetKit

@main
struct JourneyWidgets: WidgetBundle {
    var body: some Widget {
        DepartureWidget()
        TripWidget()
    }
}

private struct Departure: TimelineEntry {
    let date: Date
}

private struct Timetable: TimelineProvider {
    func placeholder(in context: Context) -> Departure {
        Departure(date: .now)
    }

    func getSnapshot(in context: Context, completion: @escaping (Departure) -> Void) {
        completion(placeholder(in: context))
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<Departure>) -> Void) {
        completion(Timeline(entries: [placeholder(in: context)], policy: .never))
    }
}

private struct DepartureWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "Timetable", provider: Timetable()) { _ in
            VStack(alignment: .leading, spacing: 6) {
                Label("Line 4", systemImage: "tram.fill")
                    .foregroundStyle(.secondary)
                Text("09:12").font(.largeTitle.bold()).monospacedDigit()
                Text("Harbour").font(.headline)
            }
            .containerBackground(.background, for: .widget)
        }
        .configurationDisplayName("Morning trip")
        .description("A departure from the sample timetable.")
        .supportedFamilies([.systemSmall])
    }
}
