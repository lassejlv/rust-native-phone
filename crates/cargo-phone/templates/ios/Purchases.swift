import Foundation
import StoreKit

@MainActor
@objc(RNPPurchases)
public final class RNPPurchases: NSObject {
    @objc(perform:completion:)
    public static func perform(_ json: String, completion: @escaping (String) -> Void) {
        guard #available(iOS 15, *) else {
            completion(#"{"error":"unsupported"}"#)
            return
        }
        StoreBridge.perform(json) { value in
            guard let data = try? JSONSerialization.data(withJSONObject: value, options: .fragmentsAllowed) else {
                completion(#"{"error":"failed"}"#)
                return
            }
            completion(String(decoding: data, as: UTF8.self))
        }
    }
}

@available(iOS 15, *)
@MainActor
private enum StoreBridge {
    typealias Object = [String: Any]
    static var checkingOut = false
    static var updates: Task<Void, Never>?

    static func perform(_ json: String, reply: @escaping (Any) -> Void) {
        guard let request = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? Object,
              let operation = request["operation"] as? String else {
            reply(["error": "failed"])
            return
        }
        if operation == "observe" {
            updates?.cancel()
            updates = Task {
                for await result in Transaction.updates {
                    guard !Task.isCancelled else { return }
                    reply(["purchases": [await transaction(result)]])
                }
            }
            Task {
                for await result in Transaction.unfinished {
                    reply(["purchases": [await transaction(result)]])
                }
            }
            return
        }
        Task {
            do {
                switch operation {
                case "products":
                    let items = try await Product.products(for: request["ids"] as? [String] ?? [])
                    let kind = request["kind"] as? String
                    reply(["products": items.compactMap(product).filter { ($0["kind"] as? String) == kind }])
                case "purchase":
                    guard !checkingOut else { return reply(["error": "busy"]) }
                    checkingOut = true
                    defer { checkingOut = false }
                    guard AppStore.canMakePayments else { return reply(["error": "unavailable"]) }
                    guard let option = request["product"] as? Object, let id = option["id"] as? String,
                          let item = try await Product.products(for: [id]).first,
                          let current = product(item),
                          (current["kind"] as? String) == (option["kind"] as? String),
                          (current["period"] as? String) == (option["period"] as? String),
                          item.displayPrice == (option["price"] as? String) else {
                        return reply(["error": "product_unavailable"])
                    }
                    switch try await item.purchase() {
                    case .success(let result):
                        if case .unverified = result {
                            return reply(["purchase": ["unverified": await transaction(result)]])
                        }
                        reply(["purchase": ["purchased": await transaction(result)]])
                    case .pending: reply(["purchase": "pending"])
                    case .userCancelled: reply(["purchase": "cancelled"])
                    @unknown default: reply(["error": "failed"])
                    }
                case "owned", "restore":
                    if operation == "restore" { try await AppStore.sync() }
                    var owned: [Object] = []
                    for await result in Transaction.currentEntitlements {
                        owned.append(await transaction(result))
                    }
                    reply(["purchases": owned])
                case "subscription_status":
                    guard let id = request["id"] as? String,
                          let group = try await Product.products(for: [id]).first?.subscription else {
                        return reply(["error": "product_unavailable"])
                    }
                    var items: [Object] = []
                    for status in try await group.status {
                        items.append(await transaction(status.transaction, status: status))
                    }
                    reply(["purchases": items])
                case "finish":
                    for await result in Transaction.unfinished {
                        if case .verified(let item) = result, String(item.id) == (request["id"] as? String),
                           item.revocationDate == nil, !item.isUpgraded {
                            await item.finish()
                            return reply("finished")
                        }
                    }
                    reply(["error": "not_finishable"])
                default: reply(["error": "unsupported"])
                }
            } catch StoreKitError.userCancelled where operation == "purchase" {
                reply(["purchase": "cancelled"])
            } catch {
                reply(["error": "unavailable"])
            }
        }
    }

    static func product(_ item: Product) -> Object? {
        var value: Object = ["id": item.id, "name": item.displayName, "price": item.displayPrice]
        switch item.type {
        case .autoRenewable:
            guard let period = item.subscription?.subscriptionPeriod else { return nil }
            let unit: String
            switch period.unit {
            case .day: unit = "D"
            case .week: unit = "W"
            case .month: unit = "M"
            case .year: unit = "Y"
            @unknown default: return nil
            }
            value["kind"] = "subscription"
            value["period"] = "P\(period.value)\(unit)"
        case .consumable, .nonConsumable:
            value["kind"] = "one_time"
        default: return nil
        }
        return value
    }

    static func transaction(
        _ result: VerificationResult<Transaction>,
        status: Product.SubscriptionInfo.Status? = nil
    ) async -> Object {
        let item: Transaction
        let verified: Bool
        switch result {
        case .verified(let value): (item, verified) = (value, true)
        case .unverified(let value, _): (item, verified) = (value, false)
        }
        var proof: Object = [
            "verified": verified, "transaction_id": String(item.id),
            "signed_transaction": result.jwsRepresentation,
        ]
        if let date = item.expirationDate { proof["expires_at"] = Int64(date.timeIntervalSince1970) }
        let state: String
        if !verified { state = "unverified" }
        else if item.revocationDate != nil { state = "revoked" }
        else if item.isUpgraded { state = "upgraded" }
        else { state = "purchased" }
        var value: Object = [
            "product_id": item.productID, "quantity": item.purchasedQuantity,
            "state": state, "proof": ["store_kit": proof],
        ]
        var current = status
        if verified, item.productType == .autoRenewable, current == nil {
            current = await item.subscriptionStatus
        }
        if verified, let status = current {
            switch status.state {
            case .subscribed: value["subscription"] = "subscribed"
            case .expired: value["subscription"] = "expired"
            case .inGracePeriod: value["subscription"] = "grace_period"
            case .inBillingRetryPeriod: value["subscription"] = "billing_retry"
            case .revoked: value["subscription"] = "revoked"
            default: break
            }
        }
        return value
    }
}
