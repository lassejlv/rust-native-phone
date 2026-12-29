import ActivityKit

struct TransferAttributes: ActivityAttributes {
    let title: String

    struct ContentState: Codable, Hashable {
        let percent: Int
    }
}
