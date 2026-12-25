use super::*;
use crate::domain::{instrument::tests::bbri, quote::tests::sample};

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn trade(side: Side, quantity: &str, price: &str, fee: &str, day: &str) -> Trade {
    Trade {
        symbol: "BBRI".into(),
        side,
        quantity: dec(quantity),
        price: dec(price),
        currency: "IDR".into(),
        fee: dec(fee),
        usd_idr: None,
        traded_on: date(day),
    }
}

fn abroad(trade: Trade, currency: &str, rate: &str) -> Trade {
    Trade { currency: currency.into(), usd_idr: Some(dec(rate)), ..trade }
}

fn asset(symbol: &str, market: Market, currency: &str) -> Instrument {
    Instrument { symbol: symbol.into(), market, currency: currency.into(), ..bbri() }
}

fn priced(market: Market, price: &str) -> Quote {
    Quote { price: dec(price), ..sample("X", market, false, "2026-12-26T00:00:00Z") }
}

fn hold(trades: &[Trade], item: &Instrument, quote: &Quote, rate: Option<&str>) -> Holding {
    replay(trades).unwrap().holding(item, Some((quote, Status::Live)), rate.map(dec))
}

/// By hand: 100 at 3,000 plus 450, then 100 at 3,400 plus 510, cost 640,960,
/// average 3,204.80. Selling 50 at 3,600 less 540 brings 179,460 against a
/// cost of 160,240, so 19,220 is realized and 480,720 stays invested.
#[test]
fn rupiah_example_with_fees_and_a_partial_sale() {
    let trades = [
        trade(Side::Buy, "100", "3000", "450", "2026-01-05"),
        trade(Side::Buy, "100", "3400", "510", "2026-02-05"),
        trade(Side::Sell, "50", "3600", "540", "2026-03-05"),
    ];
    let mut quote = priced(Market::Idx, "3500");
    quote.change_pct = Some(dec("25"));
    let holding = hold(&trades, &bbri(), &quote, None);
    assert_eq!(holding.quantity, dec("150"));
    assert_eq!(holding.cost, dec("480720"));
    assert_eq!(holding.average_cost_native, Some(dec("3204.8")));
    assert_eq!(holding.realized, dec("19220"));
    let now = holding.valuation.unwrap();
    assert_eq!(now.value, dec("525000"));
    assert_eq!(now.unrealized, dec("44280"));
    assert_eq!(now.unrealized_pct, Some(dec("9.21")));
    assert_eq!(now.currency_gain, Decimal::ZERO);
    assert_eq!(now.latest_change, Some(dec("105000")), "525,000 was 420,000");
}

/// By hand: 10 at $100 plus $2 at 15,000 costs $1,002 or Rp15,030,000.
/// Selling 4 at $130 less $1 at 16,000 brings Rp8,304,000 against Rp6,012,000.
/// The other 6 cost $601.20 or Rp9,018,000, and are worth $720 at 17,000.
#[test]
fn dollar_example_separates_price_and_currency_gains() {
    let trades = [
        abroad(trade(Side::Buy, "10", "100", "2", "2026-01-05"), "USD", "15000"),
        abroad(trade(Side::Sell, "4", "130", "1", "2026-03-05"), "USD", "16000"),
    ];
    let item = asset("NVDA", Market::Nasdaq, "USD");
    let holding = hold(&trades, &item, &priced(Market::Nasdaq, "120"), Some("17000"));
    assert_eq!(holding.realized, dec("2292000"));
    assert_eq!(holding.cost, dec("9018000"));
    let now = holding.valuation.unwrap();
    assert_eq!(now.value, dec("12240000"));
    assert_eq!(now.unrealized, dec("3222000"));
    assert_eq!(now.price_gain, dec("2019600"), "$118.80 at 17,000");
    assert_eq!(now.currency_gain, dec("1202400"), "$601.20 times 2,000");
}

/// By hand: 0.5 BTC for Rp400,000,000 plus Rp1,000,000 at 16,000 cost $25,062.50.
#[test]
fn crypto_bought_in_rupiah_keeps_its_exact_cost() {
    let buy = abroad(trade(Side::Buy, "0.5", "800000000", "1000000", "2026-01-05"), "IDR", "16000");
    let item = asset("BTC", Market::Crypto, "USDT");
    let holding = hold(&[buy], &item, &priced(Market::Crypto, "60000"), Some("16000"));
    assert_eq!(holding.cost, dec("401000000"));
    assert_eq!(holding.average_cost_native, Some(dec("50125")));
    let now = holding.valuation.unwrap();
    assert_eq!(now.unrealized, dec("79000000"));
    assert_eq!(now.currency_gain, Decimal::ZERO);
}

/// 3,110.34768 dollars an ounce is exactly 100 dollars a gram.
#[test]
fn gold_is_held_in_grams() {
    let buy = abroad(trade(Side::Buy, "10", "1500000", "0", "2026-01-05"), "IDR", "16000");
    let item = asset("XAU", Market::Gold, "USD");
    let holding = hold(&[buy], &item, &priced(Market::Gold, "3110.34768"), Some("17000"));
    assert_eq!(holding.valuation.unwrap().value, dec("17000000"));
}

#[test]
fn rejects_selling_more_than_is_held_at_that_time() {
    let buy = trade(Side::Buy, "100", "10", "0", "2026-02-01");
    let sell = |quantity, day| trade(Side::Sell, quantity, "10", "0", day);
    assert_eq!(replay(&[buy.clone(), sell("101", "2026-03-01")]), Err(Oversold));
    assert_eq!(replay(&[buy.clone(), sell("1", "2026-01-31")]), Err(Oversold));
    assert!(replay(&[sell("100", "2026-02-01"), buy]).is_ok(), "same day, any order");
}

#[test]
fn selling_everything_leaves_no_rounding_dust() {
    let trades = [
        trade(Side::Buy, "3", "10", "0", "2026-01-01"),
        trade(Side::Sell, "1", "10", "0", "2026-01-02"),
        trade(Side::Sell, "2", "10", "0", "2026-01-03"),
    ];
    let holding = hold(&trades, &bbri(), &priced(Market::Idx, "10"), None);
    assert_eq!((holding.quantity, holding.cost), (Decimal::ZERO, Decimal::ZERO));
    assert_eq!(holding.realized, Decimal::ZERO);
    assert!(holding.valuation.is_none());
}

#[test]
fn totals_leave_out_assets_without_a_price() {
    let buy = |price| trade(Side::Buy, "1", price, "0", "2026-01-01");
    let bank = |price| hold(&[buy("100")], &bbri(), &priced(Market::Idx, price), None);
    let item = asset("BTC", Market::Crypto, "USDT");
    let btc = abroad(buy("50"), "USDT", "16000");
    let unpriced = hold(&[btc], &item, &priced(Market::Crypto, "60"), None);
    let mut holdings = [unpriced, bank("50"), bank("150")];
    let totals = summarize(&mut holdings);
    assert_eq!((totals.value, totals.cost), (dec("200"), dec("200")));
    assert_eq!(totals.unpriced, ["BTC"]);
    let shares: Vec<_> =
        holdings.iter().map(|item| item.valuation.as_ref().map(|now| now.share_pct)).collect();
    assert_eq!(shares, [Some(dec("75")), Some(dec("25")), None]);
}

#[test]
fn validates_trades() {
    let today = date("2026-12-26");
    let good = trade(Side::Buy, "100", "3000", "0", "2026-12-26");
    let check = |change: fn(&mut Trade)| {
        let mut trade = good.clone();
        change(&mut trade);
        trade.validate(&bbri(), today)
    };
    assert_eq!(MAX_AMOUNT, dec("1000000000000000"));
    assert_eq!(check(|_| {}), Ok(()));
    assert!(check(|trade| trade.quantity = dec("0.5")).is_err(), "whole shares only");
    assert!(check(|trade| trade.quantity = dec("0")).is_err());
    assert!(check(|trade| trade.price = dec("-1")).is_err());
    assert!(check(|trade| trade.price = dec("0.000000001")).is_err());
    assert!(check(|trade| trade.fee = dec("-1")).is_err());
    assert!(check(|trade| trade.currency = "USD".into()).is_err());
    assert!(check(|trade| trade.usd_idr = Some(dec("16000"))).is_err());
    assert!(check(|trade| trade.traded_on = date("2026-12-27")).is_err());
    assert!(check(|trade| trade.price = dec("99999999999999")).is_err(), "total too large");

    let item = asset("BTC", Market::Crypto, "USDT");
    let btc = abroad(trade(Side::Buy, "0.001", "50000", "0", "2026-01-01"), "USDT", "16000");
    assert_eq!(btc.validate(&item, today), Ok(()));
    assert!(Trade { usd_idr: None, ..btc.clone() }.validate(&item, today).is_err());
    assert!(Trade { usd_idr: Some(dec("16")), ..btc }.validate(&item, today).is_err());
}
