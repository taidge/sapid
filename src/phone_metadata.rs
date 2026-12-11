//! Lightweight ITU-T E.164 calling-code and national-length table for `phone`.
//!
//! Used when `phone` is enabled without `phone-full-metadata`. Country calling
//! codes and valid national significant number (NSN) length bitmasks avoid
//! embedding full `libphonenumber` regexes and area-code tables in WASM builds.

pub(crate) struct Territory {
    pub(crate) id: &'static str,
    pub(crate) country_code: u16,
    pub(crate) national_prefix: &'static str,
    pub(crate) lengths_mask: u32,
}

impl Territory {
    fn accepts_len(&self, len: usize) -> bool {
        len < u32::BITS as usize && (self.lengths_mask & (1_u32 << len)) != 0
    }
}

pub(crate) struct ParsedPhone {
    pub(crate) region: &'static str,
    pub(crate) country_code: u16,
    national_prefix: &'static str,
    nsn: String,
    extension: Option<String>,
}

impl ParsedPhone {
    pub(crate) fn e164(&self) -> String {
        format!("+{}{}", self.country_code, self.nsn)
    }

    pub(crate) fn rfc3966(&self) -> String {
        match &self.extension {
            Some(ext) => format!("tel:+{}-{};ext={ext}", self.country_code, self.nsn),
            None => format!("tel:+{}-{}", self.country_code, self.nsn),
        }
    }

    pub(crate) fn format_national(&self) -> String {
        let base = if !self.national_prefix.is_empty()
            && self.national_prefix != "1"
            && !self.nsn.starts_with(self.national_prefix)
        {
            format!("{}{}", self.national_prefix, self.nsn)
        } else {
            self.nsn.clone()
        };
        append_extension(base, self.extension.as_deref())
    }

    pub(crate) fn format_international(&self) -> String {
        let base = format!("+{} {}", self.country_code, self.nsn);
        append_extension(base, self.extension.as_deref())
    }
}

fn append_extension(mut base: String, extension: Option<&str>) -> String {
    if let Some(ext) = extension {
        base.push_str(" ext. ");
        base.push_str(ext);
    }
    base
}

pub(crate) fn territory(id: &str) -> Option<&'static Territory> {
    TERRITORIES
        .binary_search_by_key(&id, |entry| entry.id)
        .ok()
        .map(|idx| &TERRITORIES[idx])
}

pub(crate) fn all_regions() -> Vec<(String, String)> {
    TERRITORIES
        .iter()
        .map(|entry| (entry.id.to_owned(), entry.id.to_owned()))
        .collect()
}

fn primary_for_code(country_code: u16) -> Option<&'static Territory> {
    CALLING_CODES
        .binary_search_by_key(&country_code, |(code, _)| *code)
        .ok()
        .map(|idx| &TERRITORIES[CALLING_CODES[idx].1])
}

fn strip_tel_scheme(input: &str) -> &str {
    let trimmed = input.trim();
    if trimmed
        .get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("tel:"))
    {
        trimmed[4..].trim_start()
    } else {
        trimmed
    }
}

fn parse_extension_digits(raw: &str) -> Option<&str> {
    let trimmed = raw
        .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '=' | '.' | ':'))
        .trim_end();
    if !trimmed.is_empty()
        && trimmed.len() <= 20
        && trimmed.bytes().all(|byte| byte.is_ascii_digit())
    {
        Some(trimmed)
    } else {
        None
    }
}

fn split_extension(input: &str) -> Option<(&str, Option<&str>)> {
    let text = strip_tel_scheme(input);
    if text.is_empty() {
        return None;
    }
    let bytes = text.as_bytes();
    let mut digits_before = 0_usize;
    for (idx, ch) in text.char_indices() {
        let rest = &text[idx..];
        if rest
            .get(..4)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(";ext"))
            && let Some(ext) = parse_extension_digits(&rest[4..])
        {
            return Some((&text[..idx], Some(ext)));
        }
        let prev_is_alpha = idx > 0 && bytes[idx - 1].is_ascii_alphabetic();
        if !prev_is_alpha {
            for keyword in ["extension", "ext"] {
                let len = keyword.len();
                if let Some((prefix, suffix)) = rest.split_at_checked(len)
                    && prefix.eq_ignore_ascii_case(keyword)
                    && !suffix
                        .as_bytes()
                        .first()
                        .is_some_and(u8::is_ascii_alphabetic)
                    && let Some(ext) = parse_extension_digits(suffix)
                {
                    return Some((&text[..idx], Some(ext)));
                }
            }
        }
        if digits_before >= 3
            && matches!(ch, 'x' | 'X' | '#' | ';' | ',')
            && let Some(ext) = parse_extension_digits(&rest[ch.len_utf8()..])
        {
            return Some((&text[..idx], Some(ext)));
        }
        if ch.is_ascii_digit() {
            digits_before += 1;
        }
    }
    Some((text, None))
}

fn extract_digits(main: &str) -> Option<(bool, String)> {
    let trimmed = main.trim();
    let (international, body) = match trimmed.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };
    let mut digits = String::with_capacity(16);
    for ch in body.chars() {
        if ch.is_ascii_digit() {
            if digits.len() >= 20 {
                return None;
            }
            digits.push(ch);
        } else if ch.is_whitespace() || matches!(ch, '-' | '.' | '(' | ')' | '/') {
            continue;
        } else {
            return None;
        }
    }
    if digits.is_empty() {
        return None;
    }
    Some((international, digits))
}

fn split_calling_code(digits: &str) -> Option<(usize, u16, &'static Territory, &str)> {
    if digits.starts_with('0') {
        return None;
    }
    for len in 1..=3.min(digits.len()) {
        let code: u16 = digits[..len].parse().ok()?;
        if let Some(primary) = primary_for_code(code) {
            return Some((len, code, primary, &digits[len..]));
        }
    }
    None
}

fn strip_national_prefix<'a>(target: &Territory, digits: &'a str) -> Option<&'a str> {
    if !target.national_prefix.is_empty()
        && let Some(stripped) = digits.strip_prefix(target.national_prefix)
        && target.accepts_len(stripped.len())
    {
        return Some(stripped);
    }
    target.accepts_len(digits.len()).then_some(digits)
}

pub(crate) fn parse(region: &str, text: &str) -> Option<ParsedPhone> {
    if text.is_empty() || text.len() > 256 || text.contains(['\r', '\n', '\0']) {
        return None;
    }
    let default_territory = territory(region)?;
    let (main, extension) = split_extension(text)?;
    let (international, digits) = extract_digits(main)?;
    let extension = extension.map(str::to_owned);
    if international {
        let (cc_len, country_code, primary, rest) = split_calling_code(&digits)?;
        let target = if default_territory.country_code == country_code {
            default_territory
        } else {
            primary
        };
        let explicit_trunk = target.national_prefix == "0"
            && main
                .char_indices()
                .filter(|(_, ch)| ch.is_ascii_digit())
                .nth(cc_len - 1)
                .is_some_and(|(index, _)| {
                    main[index + 1..]
                        .trim_start_matches(|ch: char| {
                            ch.is_whitespace() || matches!(ch, '-' | '.' | '/')
                        })
                        .starts_with("(0)")
                });
        let nsn = if explicit_trunk || !target.accepts_len(rest.len()) {
            if target.national_prefix != "0" {
                return None;
            }
            let stripped = rest.strip_prefix('0')?;
            target.accepts_len(stripped.len()).then_some(stripped)?
        } else {
            rest
        };
        if cc_len + nsn.len() > 15 {
            return None;
        }
        Some(ParsedPhone {
            region: target.id,
            country_code,
            national_prefix: target.national_prefix,
            nsn: nsn.to_owned(),
            extension,
        })
    } else {
        let nsn = strip_national_prefix(default_territory, &digits)?;
        let cc_len = if default_territory.country_code < 10 {
            1
        } else if default_territory.country_code < 100 {
            2
        } else {
            3
        };
        if cc_len + nsn.len() > 15 {
            return None;
        }
        Some(ParsedPhone {
            region: default_territory.id,
            country_code: default_territory.country_code,
            national_prefix: default_territory.national_prefix,
            nsn: nsn.to_owned(),
            extension,
        })
    }
}

#[rustfmt::skip]
const TERRITORIES: &[Territory] = &[
    Territory { id: "AC", country_code: 247, national_prefix: "", lengths_mask: 0x00060 },
    Territory { id: "AD", country_code: 376, national_prefix: "", lengths_mask: 0x00340 },
    Territory { id: "AE", country_code: 971, national_prefix: "0", lengths_mask: 0x01fe0 },
    Territory { id: "AF", country_code: 93, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "AG", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "AI", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "AL", country_code: 355, national_prefix: "0", lengths_mask: 0x003c0 },
    Territory { id: "AM", country_code: 374, national_prefix: "0", lengths_mask: 0x00100 },
    Territory { id: "AO", country_code: 244, national_prefix: "", lengths_mask: 0x00200 },
    Territory { id: "AR", country_code: 54, national_prefix: "0", lengths_mask: 0x00c00 },
    Territory { id: "AS", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "AT", country_code: 43, national_prefix: "0", lengths_mask: 0x03ff0 },
    Territory { id: "AU", country_code: 61, national_prefix: "0", lengths_mask: 0x017e0 },
    Territory { id: "AW", country_code: 297, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "AX", country_code: 358, national_prefix: "0", lengths_mask: 0x01fe0 },
    Territory { id: "AZ", country_code: 994, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "BA", country_code: 387, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "BB", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "BD", country_code: 880, national_prefix: "0", lengths_mask: 0x007c0 },
    Territory { id: "BE", country_code: 32, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "BF", country_code: 226, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "BG", country_code: 359, national_prefix: "0", lengths_mask: 0x013c0 },
    Territory { id: "BH", country_code: 973, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "BI", country_code: 257, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "BJ", country_code: 229, national_prefix: "", lengths_mask: 0x00500 },
    Territory { id: "BL", country_code: 590, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "BM", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "BN", country_code: 673, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "BO", country_code: 591, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "BQ", country_code: 599, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "BR", country_code: 55, national_prefix: "0", lengths_mask: 0x00f00 },
    Territory { id: "BS", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "BT", country_code: 975, national_prefix: "", lengths_mask: 0x00180 },
    Territory { id: "BW", country_code: 267, national_prefix: "", lengths_mask: 0x00580 },
    Territory { id: "BY", country_code: 375, national_prefix: "8", lengths_mask: 0x00fc0 },
    Territory { id: "BZ", country_code: 501, national_prefix: "", lengths_mask: 0x00880 },
    Territory { id: "CA", country_code: 1, national_prefix: "1", lengths_mask: 0x00480 },
    Territory { id: "CC", country_code: 61, national_prefix: "0", lengths_mask: 0x017c0 },
    Territory { id: "CD", country_code: 243, national_prefix: "0", lengths_mask: 0x00780 },
    Territory { id: "CF", country_code: 236, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "CG", country_code: 242, national_prefix: "", lengths_mask: 0x00200 },
    Territory { id: "CH", country_code: 41, national_prefix: "0", lengths_mask: 0x01200 },
    Territory { id: "CI", country_code: 225, national_prefix: "", lengths_mask: 0x00400 },
    Territory { id: "CK", country_code: 682, national_prefix: "", lengths_mask: 0x00020 },
    Territory { id: "CL", country_code: 56, national_prefix: "", lengths_mask: 0x00e00 },
    Territory { id: "CM", country_code: 237, national_prefix: "", lengths_mask: 0x00300 },
    Territory { id: "CN", country_code: 86, national_prefix: "0", lengths_mask: 0x01f80 },
    Territory { id: "CO", country_code: 57, national_prefix: "0", lengths_mask: 0x00d00 },
    Territory { id: "CR", country_code: 506, national_prefix: "", lengths_mask: 0x00500 },
    Territory { id: "CU", country_code: 53, national_prefix: "0", lengths_mask: 0x005c0 },
    Territory { id: "CV", country_code: 238, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "CW", country_code: 599, national_prefix: "", lengths_mask: 0x00180 },
    Territory { id: "CX", country_code: 61, national_prefix: "0", lengths_mask: 0x017c0 },
    Territory { id: "CY", country_code: 357, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "CZ", country_code: 420, national_prefix: "", lengths_mask: 0x01e00 },
    Territory { id: "DE", country_code: 49, national_prefix: "0", lengths_mask: 0x0fff0 },
    Territory { id: "DJ", country_code: 253, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "DK", country_code: 45, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "DM", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "DO", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "DZ", country_code: 213, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "EC", country_code: 593, national_prefix: "0", lengths_mask: 0x00f00 },
    Territory { id: "EE", country_code: 372, national_prefix: "", lengths_mask: 0x00580 },
    Territory { id: "EG", country_code: 20, national_prefix: "0", lengths_mask: 0x00700 },
    Territory { id: "EH", country_code: 212, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "ER", country_code: 291, national_prefix: "0", lengths_mask: 0x00080 },
    Territory { id: "ES", country_code: 34, national_prefix: "", lengths_mask: 0x00200 },
    Territory { id: "ET", country_code: 251, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "FI", country_code: 358, national_prefix: "0", lengths_mask: 0x01fe0 },
    Territory { id: "FJ", country_code: 679, national_prefix: "", lengths_mask: 0x00880 },
    Territory { id: "FK", country_code: 500, national_prefix: "", lengths_mask: 0x00020 },
    Territory { id: "FM", country_code: 691, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "FO", country_code: 298, national_prefix: "", lengths_mask: 0x00040 },
    Territory { id: "FR", country_code: 33, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "GA", country_code: 241, national_prefix: "", lengths_mask: 0x00180 },
    Territory { id: "GB", country_code: 44, national_prefix: "0", lengths_mask: 0x00680 },
    Territory { id: "GD", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "GE", country_code: 995, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "GF", country_code: 594, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "GG", country_code: 44, national_prefix: "0", lengths_mask: 0x00680 },
    Territory { id: "GH", country_code: 233, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "GI", country_code: 350, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "GL", country_code: 299, national_prefix: "", lengths_mask: 0x00040 },
    Territory { id: "GM", country_code: 220, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "GN", country_code: 224, national_prefix: "", lengths_mask: 0x00300 },
    Territory { id: "GP", country_code: 590, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "GQ", country_code: 240, national_prefix: "", lengths_mask: 0x00200 },
    Territory { id: "GR", country_code: 30, national_prefix: "", lengths_mask: 0x01c00 },
    Territory { id: "GT", country_code: 502, national_prefix: "", lengths_mask: 0x00900 },
    Territory { id: "GU", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "GW", country_code: 245, national_prefix: "", lengths_mask: 0x00280 },
    Territory { id: "GY", country_code: 592, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "HK", country_code: 852, national_prefix: "", lengths_mask: 0x00be0 },
    Territory { id: "HN", country_code: 504, national_prefix: "", lengths_mask: 0x00900 },
    Territory { id: "HR", country_code: 385, national_prefix: "0", lengths_mask: 0x00380 },
    Territory { id: "HT", country_code: 509, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "HU", country_code: 36, national_prefix: "06", lengths_mask: 0x00300 },
    Territory { id: "ID", country_code: 62, national_prefix: "0", lengths_mask: 0x3ff80 },
    Territory { id: "IE", country_code: 353, national_prefix: "0", lengths_mask: 0x00780 },
    Territory { id: "IL", country_code: 972, national_prefix: "0", lengths_mask: 0x01f80 },
    Territory { id: "IM", country_code: 44, national_prefix: "0", lengths_mask: 0x00400 },
    Territory { id: "IN", country_code: 91, national_prefix: "0", lengths_mask: 0x03f00 },
    Territory { id: "IO", country_code: 246, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "IQ", country_code: 964, national_prefix: "0", lengths_mask: 0x00700 },
    Territory { id: "IR", country_code: 98, national_prefix: "0", lengths_mask: 0x004f0 },
    Territory { id: "IS", country_code: 354, national_prefix: "", lengths_mask: 0x00280 },
    Territory { id: "IT", country_code: 39, national_prefix: "", lengths_mask: 0x01fc0 },
    Territory { id: "JE", country_code: 44, national_prefix: "0", lengths_mask: 0x00400 },
    Territory { id: "JM", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "JO", country_code: 962, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "JP", country_code: 81, national_prefix: "0", lengths_mask: 0x3ff00 },
    Territory { id: "KE", country_code: 254, national_prefix: "0", lengths_mask: 0x00780 },
    Territory { id: "KG", country_code: 996, national_prefix: "0", lengths_mask: 0x00600 },
    Territory { id: "KH", country_code: 855, national_prefix: "0", lengths_mask: 0x00700 },
    Territory { id: "KI", country_code: 686, national_prefix: "0", lengths_mask: 0x00120 },
    Territory { id: "KM", country_code: 269, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "KN", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "KP", country_code: 850, national_prefix: "0", lengths_mask: 0x00500 },
    Territory { id: "KR", country_code: 82, national_prefix: "0", lengths_mask: 0x07f60 },
    Territory { id: "KW", country_code: 965, national_prefix: "", lengths_mask: 0x00180 },
    Territory { id: "KY", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "KZ", country_code: 7, national_prefix: "8", lengths_mask: 0x04400 },
    Territory { id: "LA", country_code: 856, national_prefix: "0", lengths_mask: 0x00700 },
    Territory { id: "LB", country_code: 961, national_prefix: "0", lengths_mask: 0x00180 },
    Territory { id: "LC", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "LI", country_code: 423, national_prefix: "0", lengths_mask: 0x00280 },
    Territory { id: "LK", country_code: 94, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "LR", country_code: 231, national_prefix: "0", lengths_mask: 0x00380 },
    Territory { id: "LS", country_code: 266, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "LT", country_code: 370, national_prefix: "0", lengths_mask: 0x00100 },
    Territory { id: "LU", country_code: 352, national_prefix: "", lengths_mask: 0x00ff0 },
    Territory { id: "LV", country_code: 371, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "LY", country_code: 218, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "MA", country_code: 212, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "MC", country_code: 377, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "MD", country_code: 373, national_prefix: "0", lengths_mask: 0x00100 },
    Territory { id: "ME", country_code: 382, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "MF", country_code: 590, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "MG", country_code: 261, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "MH", country_code: 692, national_prefix: "1", lengths_mask: 0x00080 },
    Territory { id: "MK", country_code: 389, national_prefix: "0", lengths_mask: 0x00100 },
    Territory { id: "ML", country_code: 223, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "MM", country_code: 95, national_prefix: "0", lengths_mask: 0x007c0 },
    Territory { id: "MN", country_code: 976, national_prefix: "0", lengths_mask: 0x00700 },
    Territory { id: "MO", country_code: 853, national_prefix: "", lengths_mask: 0x00180 },
    Territory { id: "MP", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "MQ", country_code: 596, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "MR", country_code: 222, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "MS", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "MT", country_code: 356, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "MU", country_code: 230, national_prefix: "", lengths_mask: 0x00580 },
    Territory { id: "MV", country_code: 960, national_prefix: "", lengths_mask: 0x00480 },
    Territory { id: "MW", country_code: 265, national_prefix: "0", lengths_mask: 0x00280 },
    Territory { id: "MX", country_code: 52, national_prefix: "", lengths_mask: 0x00400 },
    Territory { id: "MY", country_code: 60, national_prefix: "0", lengths_mask: 0x00700 },
    Territory { id: "MZ", country_code: 258, national_prefix: "", lengths_mask: 0x00300 },
    Territory { id: "NA", country_code: 264, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "NC", country_code: 687, national_prefix: "", lengths_mask: 0x00040 },
    Territory { id: "NE", country_code: 227, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "NF", country_code: 672, national_prefix: "", lengths_mask: 0x00040 },
    Territory { id: "NG", country_code: 234, national_prefix: "0", lengths_mask: 0x07c00 },
    Territory { id: "NI", country_code: 505, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "NL", country_code: 31, national_prefix: "0", lengths_mask: 0x00fe0 },
    Territory { id: "NO", country_code: 47, national_prefix: "", lengths_mask: 0x00120 },
    Territory { id: "NP", country_code: 977, national_prefix: "0", lengths_mask: 0x00d00 },
    Territory { id: "NR", country_code: 674, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "NU", country_code: 683, national_prefix: "", lengths_mask: 0x00090 },
    Territory { id: "NZ", country_code: 64, national_prefix: "0", lengths_mask: 0x007e0 },
    Territory { id: "OM", country_code: 968, national_prefix: "", lengths_mask: 0x00380 },
    Territory { id: "PA", country_code: 507, national_prefix: "", lengths_mask: 0x00d80 },
    Territory { id: "PE", country_code: 51, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "PF", country_code: 689, national_prefix: "", lengths_mask: 0x00340 },
    Territory { id: "PG", country_code: 675, national_prefix: "", lengths_mask: 0x00180 },
    Territory { id: "PH", country_code: 63, national_prefix: "0", lengths_mask: 0x03f40 },
    Territory { id: "PK", country_code: 92, national_prefix: "0", lengths_mask: 0x01f00 },
    Territory { id: "PL", country_code: 48, national_prefix: "", lengths_mask: 0x007c0 },
    Territory { id: "PM", country_code: 508, national_prefix: "0", lengths_mask: 0x00240 },
    Territory { id: "PR", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "PS", country_code: 970, national_prefix: "0", lengths_mask: 0x00700 },
    Territory { id: "PT", country_code: 351, national_prefix: "", lengths_mask: 0x00200 },
    Territory { id: "PW", country_code: 680, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "PY", country_code: 595, national_prefix: "0", lengths_mask: 0x00fc0 },
    Territory { id: "QA", country_code: 974, national_prefix: "", lengths_mask: 0x00b80 },
    Territory { id: "RE", country_code: 262, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "RO", country_code: 40, national_prefix: "0", lengths_mask: 0x00240 },
    Territory { id: "RS", country_code: 381, national_prefix: "0", lengths_mask: 0x01fc0 },
    Territory { id: "RU", country_code: 7, national_prefix: "8", lengths_mask: 0x04400 },
    Territory { id: "RW", country_code: 250, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "SA", country_code: 966, national_prefix: "0", lengths_mask: 0x00600 },
    Territory { id: "SB", country_code: 677, national_prefix: "", lengths_mask: 0x000a0 },
    Territory { id: "SC", country_code: 248, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "SD", country_code: 249, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "SE", country_code: 46, national_prefix: "0", lengths_mask: 0x017c0 },
    Territory { id: "SG", country_code: 65, national_prefix: "", lengths_mask: 0x00d00 },
    Territory { id: "SH", country_code: 290, national_prefix: "", lengths_mask: 0x00030 },
    Territory { id: "SI", country_code: 386, national_prefix: "0", lengths_mask: 0x001e0 },
    Territory { id: "SJ", country_code: 47, national_prefix: "", lengths_mask: 0x00120 },
    Territory { id: "SK", country_code: 421, national_prefix: "0", lengths_mask: 0x002c0 },
    Territory { id: "SL", country_code: 232, national_prefix: "0", lengths_mask: 0x00100 },
    Territory { id: "SM", country_code: 378, national_prefix: "", lengths_mask: 0x00500 },
    Territory { id: "SN", country_code: 221, national_prefix: "", lengths_mask: 0x00200 },
    Territory { id: "SO", country_code: 252, national_prefix: "0", lengths_mask: 0x003c0 },
    Territory { id: "SR", country_code: 597, national_prefix: "", lengths_mask: 0x000c0 },
    Territory { id: "SS", country_code: 211, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "ST", country_code: 239, national_prefix: "", lengths_mask: 0x00080 },
    Territory { id: "SV", country_code: 503, national_prefix: "", lengths_mask: 0x00980 },
    Territory { id: "SX", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "SY", country_code: 963, national_prefix: "0", lengths_mask: 0x00300 },
    Territory { id: "SZ", country_code: 268, national_prefix: "", lengths_mask: 0x00300 },
    Territory { id: "TA", country_code: 290, national_prefix: "", lengths_mask: 0x00010 },
    Territory { id: "TC", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "TD", country_code: 235, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "TG", country_code: 228, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "TH", country_code: 66, national_prefix: "0", lengths_mask: 0x02700 },
    Territory { id: "TJ", country_code: 992, national_prefix: "", lengths_mask: 0x00200 },
    Territory { id: "TK", country_code: 690, national_prefix: "", lengths_mask: 0x000f0 },
    Territory { id: "TL", country_code: 670, national_prefix: "", lengths_mask: 0x00180 },
    Territory { id: "TM", country_code: 993, national_prefix: "8", lengths_mask: 0x00100 },
    Territory { id: "TN", country_code: 216, national_prefix: "", lengths_mask: 0x00100 },
    Territory { id: "TO", country_code: 676, national_prefix: "", lengths_mask: 0x000a0 },
    Territory { id: "TR", country_code: 90, national_prefix: "0", lengths_mask: 0x03480 },
    Territory { id: "TT", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "TV", country_code: 688, national_prefix: "", lengths_mask: 0x000e0 },
    Territory { id: "TW", country_code: 886, national_prefix: "0", lengths_mask: 0x00f80 },
    Territory { id: "TZ", country_code: 255, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "UA", country_code: 380, national_prefix: "0", lengths_mask: 0x00600 },
    Territory { id: "UG", country_code: 256, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "US", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "UY", country_code: 598, national_prefix: "0", lengths_mask: 0x03ff0 },
    Territory { id: "UZ", country_code: 998, national_prefix: "", lengths_mask: 0x00200 },
    Territory { id: "VA", country_code: 39, national_prefix: "", lengths_mask: 0x01fc0 },
    Territory { id: "VC", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "VE", country_code: 58, national_prefix: "0", lengths_mask: 0x00400 },
    Territory { id: "VG", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "VI", country_code: 1, national_prefix: "1", lengths_mask: 0x00400 },
    Territory { id: "VN", country_code: 84, national_prefix: "0", lengths_mask: 0x00780 },
    Territory { id: "VU", country_code: 678, national_prefix: "", lengths_mask: 0x000a0 },
    Territory { id: "WF", country_code: 681, national_prefix: "", lengths_mask: 0x00240 },
    Territory { id: "WS", country_code: 685, national_prefix: "", lengths_mask: 0x004e0 },
    Territory { id: "XK", country_code: 383, national_prefix: "0", lengths_mask: 0x01f00 },
    Territory { id: "YE", country_code: 967, national_prefix: "0", lengths_mask: 0x00380 },
    Territory { id: "YT", country_code: 262, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "ZA", country_code: 27, national_prefix: "0", lengths_mask: 0x007e0 },
    Territory { id: "ZM", country_code: 260, national_prefix: "0", lengths_mask: 0x00200 },
    Territory { id: "ZW", country_code: 263, national_prefix: "0", lengths_mask: 0x007e0 },
];

const CALLING_CODES: &[(u16, usize)] = &[
    (1, 227),
    (7, 186),
    (20, 63),
    (27, 242),
    (30, 87),
    (31, 162),
    (32, 19),
    (33, 73),
    (34, 66),
    (36, 96),
    (39, 106),
    (40, 184),
    (41, 41),
    (43, 11),
    (44, 75),
    (45, 57),
    (46, 192),
    (47, 163),
    (48, 175),
    (49, 55),
    (51, 170),
    (52, 153),
    (53, 49),
    (54, 9),
    (55, 30),
    (56, 44),
    (57, 47),
    (58, 232),
    (60, 154),
    (61, 12),
    (62, 97),
    (63, 173),
    (64, 167),
    (65, 193),
    (66, 213),
    (81, 110),
    (82, 118),
    (84, 235),
    (86, 46),
    (90, 220),
    (91, 101),
    (92, 174),
    (93, 3),
    (94, 126),
    (95, 142),
    (98, 104),
    (211, 203),
    (212, 133),
    (213, 60),
    (216, 218),
    (218, 132),
    (220, 83),
    (221, 200),
    (222, 147),
    (223, 141),
    (224, 84),
    (225, 42),
    (226, 20),
    (227, 158),
    (228, 212),
    (229, 24),
    (230, 150),
    (231, 127),
    (232, 198),
    (233, 80),
    (234, 160),
    (235, 211),
    (236, 39),
    (237, 45),
    (238, 50),
    (239, 204),
    (240, 86),
    (241, 74),
    (242, 40),
    (243, 38),
    (244, 8),
    (245, 90),
    (246, 102),
    (247, 0),
    (248, 190),
    (249, 191),
    (250, 187),
    (251, 67),
    (252, 201),
    (253, 56),
    (254, 111),
    (255, 224),
    (256, 226),
    (257, 23),
    (258, 155),
    (260, 243),
    (261, 138),
    (262, 183),
    (263, 244),
    (264, 156),
    (265, 152),
    (266, 128),
    (267, 33),
    (268, 208),
    (269, 115),
    (290, 194),
    (291, 65),
    (297, 13),
    (298, 72),
    (299, 82),
    (350, 81),
    (351, 179),
    (352, 130),
    (353, 98),
    (354, 105),
    (355, 6),
    (356, 149),
    (357, 53),
    (358, 68),
    (359, 21),
    (370, 129),
    (371, 131),
    (372, 62),
    (373, 135),
    (374, 7),
    (375, 34),
    (376, 1),
    (377, 134),
    (378, 199),
    (380, 225),
    (381, 185),
    (382, 136),
    (383, 239),
    (385, 94),
    (386, 195),
    (387, 16),
    (389, 140),
    (420, 54),
    (421, 197),
    (423, 125),
    (500, 70),
    (501, 35),
    (502, 88),
    (503, 205),
    (504, 93),
    (505, 161),
    (506, 48),
    (507, 169),
    (508, 176),
    (509, 95),
    (590, 85),
    (591, 28),
    (592, 91),
    (593, 61),
    (594, 78),
    (595, 181),
    (596, 146),
    (597, 202),
    (598, 228),
    (599, 51),
    (670, 216),
    (672, 159),
    (673, 27),
    (674, 165),
    (675, 172),
    (676, 219),
    (677, 189),
    (678, 236),
    (679, 69),
    (680, 180),
    (681, 237),
    (682, 43),
    (683, 166),
    (685, 238),
    (686, 114),
    (687, 157),
    (688, 222),
    (689, 171),
    (690, 215),
    (691, 71),
    (692, 139),
    (850, 117),
    (852, 92),
    (853, 144),
    (855, 113),
    (856, 122),
    (880, 18),
    (886, 223),
    (960, 151),
    (961, 123),
    (962, 109),
    (963, 207),
    (964, 103),
    (965, 119),
    (966, 188),
    (967, 240),
    (968, 168),
    (970, 178),
    (971, 2),
    (972, 99),
    (973, 22),
    (974, 182),
    (975, 32),
    (976, 143),
    (977, 164),
    (992, 214),
    (993, 217),
    (994, 15),
    (995, 77),
    (996, 112),
    (998, 229),
];
