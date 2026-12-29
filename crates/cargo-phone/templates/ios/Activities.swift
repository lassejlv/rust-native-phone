import ActivityKit
import Foundation

private typealias RNPActivityModel = {{attributes}}
private typealias Running = ActivityKit.Activity<RNPActivityModel>

private struct Content: Codable {
    let state: String
    let stale_at: Int64?

    func decode() throws -> ActivityContent<RNPActivityModel.ContentState> {
        let value = try JSONDecoder().decode(RNPActivityModel.ContentState.self, from: Data(state.utf8))
        return ActivityContent(state: value, staleDate: stale_at.map { Date(timeIntervalSince1970: Double($0)) })
    }
}

private struct Snapshot: Encodable {
    let id: String
    let attributes: String
    let content: Content
    let stale: Bool

    init(_ activity: Running) throws {
        let current = activity.content
        id = activity.id
        attributes = try encodeJSON(activity.attributes)
        content = Content(
            state: try encodeJSON(current.state),
            stale_at: current.staleDate.flatMap { Int64(exactly: $0.timeIntervalSince1970.rounded(.down)) }
        )
        stale = activity.activityState == .stale
    }
}

private func encodeJSON<T: Encodable>(_ value: T) throws -> String {
    String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
}

private struct Request: Decodable {
    enum Operation: String, Decodable { case start, update, end, list }
    let operation: Operation
    let attributes: String?
    let push: Bool?
    let id: String?
    let content: Content?
}

@MainActor
@objc(RNPActivities)
public final class RNPActivities: NSObject {
    private static var receive: ((String, String) -> Void)?
    private static var watching: [String: Task<Void, Never>] = [:]
    private static var pending: Task<Void, Never>?

    @objc(observe:)
    public static func observe(_ callback: @escaping (String, String) -> Void) {
        receive = callback
        Task {
            for activity in Running.activities { watch(activity) }
            for await activity in Running.activityUpdates { watch(activity) }
        }
    }

    private static func watch(_ activity: Running) {
        let id = activity.id
        guard watching[id] == nil, activity.activityState == .active || activity.activityState == .stale else { return }
        watching[id] = Task {
            var previous: Data?
            @MainActor func send(_ token: Data) {
                guard token != previous, !Task.isCancelled else { return }
                previous = token
                receive?(id, token.map { String(format: "%02x", $0) }.joined())
            }
            if let token = activity.pushToken { send(token) }
            for await token in activity.pushTokenUpdates { send(token) }
        }
        Task {
            defer { watching.removeValue(forKey: id)?.cancel() }
            for await state in activity.activityStateUpdates {
                if state == .ended || state == .dismissed { break }
            }
        }
    }

    @objc(perform:completion:)
    public static func perform(_ json: String, completion: @escaping (String, String?) -> Void) {
        let prior = pending
        pending = Task {
            await prior?.value
            do {
                let request = try JSONDecoder().decode(Request.self, from: Data(json.utf8))
                let result = try await run(request)
                completion(result, nil)
            } catch is DecodingError {
                completion("", "JSON does not match the widget’s attributes or content state.")
            } catch {
                completion("", error.localizedDescription)
            }
        }
    }

    private static func run(_ request: Request) async throws -> String {
        switch request.operation {
        case .start:
            guard let json = request.attributes, let content = request.content else {
                throw CocoaError(.coderValueNotFound)
            }
            let attributes = try JSONDecoder().decode(RNPActivityModel.self, from: Data(json.utf8))
            let activity = try Running.request(
                attributes: attributes, content: try content.decode(),
                pushType: request.push == true ? .token : nil
            )
            watch(activity)
            return activity.id
        case .list:
            let active = Running.activities.filter { $0.activityState == .active || $0.activityState == .stale }
            return try encodeJSON(active.map(Snapshot.init))
        case .update, .end:
            guard let activity = Running.activities.first(where: {
                $0.id == request.id && ($0.activityState == .active || $0.activityState == .stale)
            }) else {
                throw NSError(domain: "RNPActivities", code: 1,
                              userInfo: [NSLocalizedDescriptionKey: "This activity has ended."])
            }
            if request.operation == .end {
                await activity.end(nil, dismissalPolicy: .immediate)
            } else {
                guard let content = request.content else { throw CocoaError(.coderValueNotFound) }
                await activity.update(try content.decode())
            }
            return activity.id
        }
    }
}
