import ActivityKit

struct LineStatus: ActivityAttributes {
    let line: String
    let destination: String

    struct ContentState: Codable, Hashable {
        let stop: String
        let progress: Int
    }
}
