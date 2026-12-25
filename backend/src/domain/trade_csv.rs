//! The portfolio as a CSV file, for backups and for entering many trades.
//! No field holds free text, so nothing needs quoting.

use super::portfolio::{Side, Trade};

const HEADER: &str = "date,symbol,side,quantity,price,currency,fee,usd_idr";

pub fn write<'a>(trades: impl IntoIterator<Item = &'a Trade>) -> String {
    let mut text = format!("{HEADER}\n");
    for trade in trades {
        let rate = trade.usd_idr.map(|rate| rate.normalize().to_string()).unwrap_or_default();
        text += &format!(
            "{},{},{},{},{},{},{},{rate}\n",
            trade.traded_on,
            trade.symbol,
            trade.side.as_str(),
            trade.quantity.normalize(),
            trade.price.normalize(),
            trade.currency,
            trade.fee.normalize(),
        );
    }
    text
}

/// Returns each trade with its line number, or a message naming the bad line.
pub fn read(text: &str) -> Result<Vec<(usize, Trade)>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines().map(str::trim).enumerate();
    if lines.next().is_none_or(|(_, header)| header != HEADER) {
        return Err(format!("the first line must be {HEADER}"));
    }
    lines
        .filter(|(_, line)| !line.is_empty())
        .map(|(index, line)| {
            let number = index + 1;
            let trade = parse(line).map_err(|field| format!("line {number}: check the {field}"))?;
            Ok((number, trade))
        })
        .collect()
}

fn parse(line: &str) -> Result<Trade, &'static str> {
    let fields: Vec<&str> = line.split(',').map(str::trim).collect();
    let [date, symbol, side, quantity, price, currency, fee, rate] = fields[..] else {
        return Err("number of columns");
    };
    let optional = |text: &str| if text.is_empty() { Ok(None) } else { text.parse().map(Some) };
    Ok(Trade {
        symbol: symbol.into(),
        side: Side::try_from(side.to_lowercase()).map_err(|_| "side")?,
        quantity: quantity.parse().map_err(|_| "quantity")?,
        price: price.parse().map_err(|_| "price")?,
        currency: currency.into(),
        fee: optional(fee).map_err(|_| "fee")?.unwrap_or_default(),
        usd_idr: optional(rate).map_err(|_| "usd_idr")?,
        traded_on: date.parse().map_err(|_| "date")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "date,symbol,side,quantity,price,currency,fee,usd_idr\n\
                        2026-01-05,BBRI,buy,100,3000,IDR,450,\n\
                        2026-02-05,BTC,sell,0.5,50000.25,USDT,0,16500\n";

    #[test]
    fn a_file_survives_a_round_trip() {
        let trades: Vec<Trade> = read(FILE).unwrap().into_iter().map(|(_, trade)| trade).collect();
        assert_eq!(trades.len(), 2);
        assert_eq!(write(&trades), FILE);
    }

    #[test]
    fn accepts_files_saved_by_a_spreadsheet() {
        let saved = format!("\u{feff}{}\r\n", FILE.replace('\n', "\r\n"));
        assert_eq!(read(&saved).unwrap().len(), 2);
    }

    #[test]
    fn names_the_bad_line() {
        let bad = FILE.replace("0.5", "half");
        assert_eq!(read(&bad).unwrap_err(), "line 3: check the quantity");
        assert_eq!(read(&format!("{FILE}1,2")).unwrap_err(), "line 4: check the number of columns");
        assert!(read("").is_err());
        assert!(read("a,b\n").is_err());
    }
}
