fn format_with_thousands(amount: f64) -> String {
    let neg = amount < 0.0;
    let abs = amount.abs();
    let raw = format!("{:.2}", abs);
    let Some((int_part, frac_part)) = raw.split_once('.') else {
        return raw;
    };
    let mut with_commas = String::with_capacity(int_part.len() + int_part.len() / 3 + 4);
    if neg {
        with_commas.push('-');
    }
    let digits = int_part.as_bytes();
    for (i, &b) in digits.iter().enumerate() {
        let rem = digits.len() - i;
        if i > 0 && rem.is_multiple_of(3) {
            with_commas.push(',');
        }
        with_commas.push(b as char);
    }
    with_commas.push('.');
    with_commas.push_str(frac_part);
    with_commas
}

pub fn format_price(amount: f64, currency: Option<&str>) -> String {
    let code = currency.unwrap_or("USD").trim();
    let sym = match code.to_ascii_uppercase().as_str() {
        "USD" | "$" => Some("$"),
        "EUR" | "€" => Some("€"),
        "GBP" | "£" => Some("£"),
        "JPY" | "¥" => Some("¥"),
        "BRL" => Some("R$"),
        "CAD" => Some("CA$"),
        "AUD" => Some("A$"),
        "MXN" => Some("MX$"),
        "KRW" => Some("₩"),
        _ => None,
    };
    let num = format_with_thousands(amount);
    if let Some(s) = sym {
        format!("{}{}", s, num)
    } else {
        format!("{} {}", code, num)
    }
}
