package dev.rustnative.phone

import android.app.Activity
import android.os.Handler
import android.os.Looper
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClient.BillingResponseCode as Code
import com.android.billingclient.api.BillingClient.ProductType
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.ConsumeParams
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import java.lang.ref.WeakReference
import org.json.JSONArray
import org.json.JSONObject

internal object Purchases {
    private val main = Handler(Looper.getMainLooper())
    private lateinit var client: BillingClient
    private var connected = false
    private var observing = false
    private var activity = WeakReference<Activity>(null)
    private val waiting = mutableListOf<(BillingResult) -> Unit>()
    private class Checkout(val token: Int, val id: String)
    private var checkout: Checkout? = null

    fun resumed(owner: Activity) {
        activity = WeakReference(owner)
        if (observing) connect(owner, null) { owned(null) }
    }

    fun perform(owner: Activity, token: Int, request: String) {
        activity = WeakReference(owner)
        val params = JSONObject(request)
        val operation = params.getString("operation")
        if (operation == "observe") {
            observing = true
            return
        }
        connect(owner, token) {
            when (operation) {
                "products" -> {
                    val ids = params.getJSONArray("ids")
                    val list = (0 until ids.length()).map(ids::getString).distinct()
                    products(token, params.getString("kind"), list) { options ->
                        send(token, JSONObject().put("products", JSONArray(options.map { it.json })))
                    }
                }
                "purchase" -> buy(token, params.getJSONObject("product"))
                "owned", "restore" -> owned(token)
                "finish", "consume" -> complete(token, params.getString("id"), operation == "consume")
                else -> error(token, "unsupported")
            }
        }
    }

    private fun connect(owner: Activity, token: Int?, run: () -> Unit) {
        if (connected) return run()
        waiting.add { result ->
            if (result.responseCode == Code.OK) run() else failed(token, result)
        }
        if (waiting.size > 1) return
        client = BillingClient.newBuilder(owner.applicationContext)
            .setListener { result, items -> main.post { updated(result, items.orEmpty()) } }
            .enablePendingPurchases(PendingPurchasesParams.newBuilder()
                .enableOneTimeProducts().enablePrepaidPlans().build())
            .enableAutoServiceReconnection()
            .build()
        client.startConnection(object : BillingClientStateListener {
            override fun onBillingSetupFinished(result: BillingResult) {
                main.post {
                    connected = result.responseCode == Code.OK
                    if (!connected) client.endConnection()
                    val requests = waiting.toList()
                    waiting.clear()
                    requests.forEach { it(result) }
                }
            }
            override fun onBillingServiceDisconnected() = Unit
        })
    }

    private class Option(val product: ProductDetails, val offer: String?, val json: JSONObject)

    private fun options(details: ProductDetails): List<Option> {
        fun option(kind: String, price: String, period: String?, plan: String?, offer: String?) =
            Option(details, offer, JSONObject().put("kind", kind).put("id", details.productId)
                .put("name", details.name).put("price", price).put("period", period).put("plan", plan))
        if (details.productType == ProductType.SUBS) {
            return details.subscriptionOfferDetails.orEmpty().mapNotNull { offer ->
                if (offer.offerId != null || offer.installmentPlanDetails != null) return@mapNotNull null
                val price = offer.pricingPhases.pricingPhaseList.singleOrNull() ?: return@mapNotNull null
                option("subscription", price.formattedPrice, price.billingPeriod, offer.basePlanId, offer.offerToken)
            }
        }
        val offers = details.oneTimePurchaseOfferDetailsList ?: listOfNotNull(details.oneTimePurchaseOfferDetails)
        return offers.filter { it.offerId == null && it.rentalDetails == null && it.preorderDetails == null }
            .map { option("one_time", it.formattedPrice, null, it.purchaseOptionId, it.offerToken) }
    }

    private fun products(token: Int, kind: String, ids: List<String>, done: (List<Option>) -> Unit) {
        if (ids.isEmpty()) return done(emptyList())
        if (ids.size > 20 || ids.any { it.isBlank() }) return error(token, "product_unavailable")
        val type = if (kind == "subscription") ProductType.SUBS else ProductType.INAPP
        val products = ids.map {
            QueryProductDetailsParams.Product.newBuilder().setProductId(it).setProductType(type).build()
        }
        val query = QueryProductDetailsParams.newBuilder().setProductList(products).build()
        client.queryProductDetailsAsync(query) { result, response ->
            main.post {
                if (result.responseCode != Code.OK) failed(token, result)
                else done(response.productDetailsList.flatMap(::options))
            }
        }
    }

    private fun buy(token: Int, product: JSONObject) {
        if (checkout != null) return error(token, "busy")
        val id = product.getString("id")
        products(token, product.getString("kind"), listOf(id)) { options ->
            if (checkout != null) return@products error(token, "busy")
            val owner = activity.get()?.takeUnless { it.isFinishing }
                ?: return@products error(token, "unavailable")
            val selected = options.singleOrNull { option ->
                listOf("id", "price", "period", "plan").all { key ->
                    option.json.opt(key) == product.opt(key) || (option.json.isNull(key) && product.isNull(key))
                }
            } ?: return@products error(token, "product_unavailable")
            val item = BillingFlowParams.ProductDetailsParams.newBuilder().setProductDetails(selected.product)
            selected.offer?.takeIf { it.isNotEmpty() }?.let { item.setOfferToken(it) }
            val flow = BillingFlowParams.newBuilder().setProductDetailsParamsList(listOf(item.build())).build()
            checkout = Checkout(token, id)
            val result = client.launchBillingFlow(owner, flow)
            if (result.responseCode != Code.OK) {
                checkout = null
                failed(token, result)
            }
        }
    }

    private fun updated(result: BillingResult, items: List<Purchase>) {
        val current = checkout
        if (result.responseCode != Code.OK || items.isEmpty()) {
            checkout = null
            if (current != null || observing) failed(current?.token, result)
            return
        }
        val changes = JSONArray()
        for (purchase in items) {
            for (item in purchase.productsList) {
                val value = transaction(purchase, item)
                if (checkout?.id == item.productId && current != null) {
                    checkout = null
                    when (purchase.purchaseState) {
                        Purchase.PurchaseState.PENDING -> send(current.token, JSONObject().put("purchase", "pending"))
                        Purchase.PurchaseState.PURCHASED -> send(current.token,
                            JSONObject().put("purchase", JSONObject().put("purchased", value)))
                        else -> error(current.token, "failed")
                    }
                } else if (value != null) {
                    changes.put(value)
                }
            }
        }
        if (observing && changes.length() > 0) send(null, JSONObject().put("purchases", changes))
    }

    private fun transaction(purchase: Purchase, item: Purchase.Product): JSONObject? {
        val state = when (purchase.purchaseState) {
            Purchase.PurchaseState.PURCHASED -> "purchased"
            Purchase.PurchaseState.PENDING -> "pending"
            else -> return null
        }
        val subscription = when {
            purchase.isSuspended -> "suspended"
            item.isAutoRenewing == true -> "renewing"
            item.isAutoRenewing == false -> "not_renewing"
            else -> null
        }
        val proof = JSONObject().put("token", purchase.purchaseToken).put("acknowledged", purchase.isAcknowledged)
        return JSONObject().put("product_id", item.productId).put("quantity", item.quantity)
            .put("proof", JSONObject().put("play", proof)).put("state", state).put("subscription", subscription)
    }

    private fun query(token: Int?, type: String, done: (List<Purchase>) -> Unit) {
        val query = QueryPurchasesParams.newBuilder().setProductType(type)
        if (type == ProductType.SUBS) query.includeSuspendedSubscriptions(true)
        client.queryPurchasesAsync(query.build()) { result, items ->
            main.post {
                if (result.responseCode != Code.OK) failed(token, result) else done(items)
            }
        }
    }

    private fun owned(token: Int?) {
        query(token, ProductType.INAPP) { items ->
            query(token, ProductType.SUBS) { subscriptions ->
                val all = JSONArray()
                for (purchase in items + subscriptions) {
                    for (item in purchase.productsList) {
                        transaction(purchase, item)?.let { all.put(it) }
                    }
                }
                send(token, JSONObject().put("purchases", all))
            }
        }
    }

    private fun complete(token: Int, id: String, consume: Boolean) {
        fun finish(item: Purchase?) {
            if (item == null || item.purchaseState != Purchase.PurchaseState.PURCHASED ||
                item.isSuspended || (!consume && item.isAcknowledged)) return error(token, "not_finishable")
            fun finished(result: BillingResult) {
                main.post {
                    if (result.responseCode == Code.OK) send(token, JSONObject.quote("finished"))
                    else failed(token, result)
                }
            }
            if (consume) {
                val params = ConsumeParams.newBuilder().setPurchaseToken(id).build()
                client.consumeAsync(params) { result, _ -> finished(result) }
            } else {
                val params = AcknowledgePurchaseParams.newBuilder().setPurchaseToken(id).build()
                client.acknowledgePurchase(params) { result -> finished(result) }
            }
        }
        query(token, ProductType.INAPP) { items ->
            val item = items.find { it.purchaseToken == id }
            if (item != null || consume) finish(item)
            else query(token, ProductType.SUBS) { subs -> finish(subs.find { it.purchaseToken == id }) }
        }
    }

    private fun failed(token: Int?, result: BillingResult) {
        when (result.responseCode) {
            Code.USER_CANCELED -> send(token, JSONObject().put("purchase", "cancelled"))
            Code.ITEM_ALREADY_OWNED -> error(token, "already_owned")
            Code.ITEM_UNAVAILABLE -> error(token, "product_unavailable")
            Code.ITEM_NOT_OWNED -> error(token, "not_finishable")
            Code.FEATURE_NOT_SUPPORTED -> error(token, "unsupported")
            Code.BILLING_UNAVAILABLE, Code.SERVICE_UNAVAILABLE, Code.SERVICE_DISCONNECTED,
            Code.NETWORK_ERROR -> error(token, "unavailable")
            else -> error(token, "failed")
        }
    }

    private fun error(token: Int?, code: String) = send(token, JSONObject().put("error", code))

    private fun send(token: Int?, reply: Any) {
        Native.reply(token ?: 0, if (token == null) Native.PURCHASE_UPDATE else Native.STORE, 0, reply.toString())
    }
}
