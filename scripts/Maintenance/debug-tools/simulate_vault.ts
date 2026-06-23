const priceDecimals = 9n;
const currentPrice = 1200000000n; // 1.2
const priceMultiplier = 10n ** priceDecimals;

function fetch_forward_price(asset_amount: bigint): bigint {
    const val = (currentPrice * asset_amount) / priceMultiplier;
    return val;
}

function fetch_inverse_price(usd_amount: bigint): bigint {
    const val = (usd_amount * priceMultiplier) / currentPrice;
    return val;
}

// Deposit
let deposit_value_usd = 0n;
let asset_deposit_net = 0n;

const deposits = [50000n, 60000n, 55000n, 70000n]; // stroops
for (const d of deposits) {
    const asset_value = d * (10n ** 11n); // convert to 18 decimals
    const stable_value_gross = fetch_forward_price(asset_value);
    
    asset_deposit_net += asset_value;
    deposit_value_usd += stable_value_gross;
}

// Yield Dist
const usd_value_now = fetch_forward_price(asset_deposit_net);
const diff = usd_value_now - deposit_value_usd;
if (diff > 0n) {
    const yield_asset = fetch_inverse_price(diff);
    asset_deposit_net -= yield_asset;
}

console.log(`After yield: asset_deposit_net=${asset_deposit_net}, deposit_value_usd=${deposit_value_usd}`);

// Withdraws
for (const d of deposits) {
    const asset_value = d * (10n ** 11n); 
    const stable_value_net = fetch_forward_price(asset_value);
    
    // Check solvency
    const current_usd = fetch_forward_price(asset_deposit_net);
    console.log(`Checking solvency: current_usd=${current_usd}, required=${deposit_value_usd}`);
    if (current_usd < deposit_value_usd) {
        console.log(`❌ INSUFFICIENT VAULT VALUE! Deficit: ${deposit_value_usd - current_usd}`);
    }
    
    const withdraw_asset = fetch_inverse_price(stable_value_net);
    asset_deposit_net -= withdraw_asset;
    deposit_value_usd -= stable_value_net;
}
