//! The name, price and picture of a product from the page of its shop: Open Graph tags, JSON-LD
//! and microdata, nothing guessed from the text of the page.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

use core_kit::kit::decimal_math;
use core_kit::kit::text;
use core_kit::model::Wish;
use core_kit::{AmountE4, CurrencyCode, Decimal};

use crate::regex::Regex;

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ProductPageMetadata {
    pub name: Option<String>,
    pub price_e4: Option<AmountE4>,
    pub currency: Option<CurrencyCode>,
    /// The absolute address of the picture, `http` or `https` only.
    pub image_url: Option<String>,
}

impl ProductPageMetadata {
    /// The wish with the page's name, and its price only together with the page's currency.
    pub fn applying(&self, original: &Wish) -> Wish {
        let mut wish = original.clone();
        if let Some(name) = &self.name {
            wish.name = name.clone();
        }
        if let (Some(price), Some(currency)) = (self.price_e4, &self.currency) {
            wish.price_e4 = Some(price);
            wish.currency = currency.clone();
        }
        wish
    }
}

fn regex(pattern: &str) -> Regex {
    Regex::known(pattern)
}

static COMMENTS: LazyLock<Regex> = LazyLock::new(|| regex(r"(?s)<!--.*?-->"));
static SCRIPTS_AND_STYLES: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?is)<(?:script|style)\b[^>]*>.*?</(?:script|style)\s*>"));
static META: LazyLock<Regex> = LazyLock::new(|| regex(r#"(?is)<meta\b((?:[^>"']|"[^"]*"|'[^']*')*)>"#));
static SCRIPT: LazyLock<Regex> = LazyLock::new(|| regex(r"(?is)<script\b([^>]*)>(.*?)</script\s*>"));
static TAG: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"(?is)<(/?)([a-z][a-z0-9:-]*)\b((?:[^>"']|"[^"]*"|'[^']*')*)>([^<]*)"#));
static ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"([a-zA-Z_:][a-zA-Z0-9_.:-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#));
static CODE: LazyLock<Regex> = LazyLock::new(|| regex(r"^[A-Z]{3}$"));
static PRICE: LazyLock<Regex> = LazyLock::new(|| regex(r"^[0-9]+(?:[.,][0-9]{1,4})?$"));
static NUMERIC_ENTITY: LazyLock<Regex> = LazyLock::new(|| regex(r"&#(x[0-9a-fA-F]+|[0-9]+);"));

/// Every match with every group, a group that took no part as an empty text.
fn matches(expression: &Regex, source: &str) -> Vec<Vec<String>> {
    expression
        .matches(source)
        .into_iter()
        .map(|m| (0..=expression.group_count()).map(|i| m.group(i, source).unwrap_or("").to_string()).collect())
        .collect()
}

pub struct ProductPageParser;

impl ProductPageParser {
    pub fn parse(html: &str, page_url: &str) -> Option<ProductPageMetadata> {
        let without_comments = COMMENTS.replace_all(html, "");
        let markup = SCRIPTS_AND_STYLES.replace_all(&without_comments, "");
        let mut graph: HashMap<String, String> = HashMap::new();
        for found in matches(&META, &markup) {
            let attributes = Self::attributes(&found[1]);
            if let Some(key) = attributes.get("property").or_else(|| attributes.get("name"))
                && let Some(content) = attributes.get("content")
            {
                graph.insert(text::lowercased(key), Self::unescape(content));
            }
        }
        let get = |key: &str| graph.get(key).map(String::as_str);
        let mut result = Self::metadata(
            get("og:title"),
            get("product:price:amount").or_else(|| get("og:price:amount")),
            get("product:price:currency").or_else(|| get("og:price:currency")),
            get("og:image").or_else(|| get("og:image:url")),
            page_url,
        );
        for script in matches(&SCRIPT, &without_comments) {
            let script_type = Self::attributes(&script[1]).get("type").map(|t| text::lowercased(t));
            if script_type.as_deref() != Some("application/ld+json") {
                continue;
            }
            let Ok(node) = serde_json::from_str::<Value>(&script[2]) else { continue };
            let Some(product) = Self::product(&node) else { continue };
            let offers = product.get("offers").and_then(|o| Self::objects(o).into_iter().next());
            let offer_text = |key: &str| offers.and_then(|o| o.get(key)).and_then(Self::text);
            let structured = Self::metadata(
                product.get("name").and_then(Self::text).as_deref(),
                offer_text("price").or_else(|| offer_text("lowPrice")).as_deref(),
                offer_text("priceCurrency").as_deref(),
                product.get("image").and_then(Self::image).as_deref(),
                page_url,
            );
            result = Self::merging(structured, result);
            break;
        }
        result = Self::merging(result, Self::microdata(&markup, page_url));
        if result.name.is_none() && result.price_e4.is_none() && result.image_url.is_none() {
            return None;
        }
        Some(result)
    }

    fn merging(preferred: ProductPageMetadata, fallback: ProductPageMetadata) -> ProductPageMetadata {
        let has_price = preferred.price_e4.is_some() && preferred.currency.is_some();
        let fallback_price = fallback.price_e4.is_some() && fallback.currency.is_some();
        let (price_e4, currency) = if has_price {
            (preferred.price_e4, preferred.currency)
        } else if fallback_price {
            (fallback.price_e4, fallback.currency)
        } else {
            (None, None)
        };
        ProductPageMetadata {
            name: preferred.name.or(fallback.name),
            price_e4,
            currency,
            image_url: preferred.image_url.or(fallback.image_url),
        }
    }

    fn metadata(
        name: Option<&str>,
        price: Option<&str>,
        currency: Option<&str>,
        image: Option<&str>,
        page_url: &str,
    ) -> ProductPageMetadata {
        let code = currency.map(|c| text::uppercased(text::trimmed(c)));
        let valid_code = code.filter(|c| CODE.is_match(c)).map(|c| CurrencyCode::new(&c));
        let amount = price.map(text::trimmed).and_then(|value| {
            if !PRICE.is_match(value) {
                return None;
            }
            let decimal = decimal_math::foundation_decimal(&value.replace(',', "."))?;
            if decimal < Decimal::ZERO {
                return None;
            }
            AmountE4::from_decimal(decimal).ok()
        });
        let title = name.map(|n| text::trimmed(&Self::unescape(n)).to_string());
        let image_url = image.and_then(|i| page_address::resolve(&Self::unescape(i), page_url)).filter(|url| {
            let parts = page_address::Parts::of(url);
            parts.as_ref().is_some_and(|p| {
                ["http", "https"].contains(&text::lowercased(p.scheme).as_str())
                    && p.host.is_some_and(|h| !h.is_empty())
                    && !p.has_user
            })
        });
        ProductPageMetadata {
            name: title.filter(|t| !t.is_empty()),
            price_e4: if valid_code.is_none() { None } else { amount },
            currency: if amount.is_none() { None } else { valid_code },
            image_url,
        }
    }

    fn microdata(html: &str, page_url: &str) -> ProductPageMetadata {
        // Only the first Product scope supplies fields. Offers may be nested inside that scope.
        let tokens = matches(&TAG, html);
        let mut depth: i64 = 0;
        let mut product_depth: Option<i64> = None;
        let mut ignored_depth: Option<i64> = None;
        let mut title_depth: Option<i64> = None;
        let mut title_parts: Vec<String> = Vec::new();
        let mut values: HashMap<String, String> = HashMap::new();
        const VOID_TAGS: &[&str] = &["meta", "img", "link", "input", "br", "hr", "source", "area", "embed", "wbr"];
        for token in tokens {
            let tag = text::lowercased(&token[2]);
            if token[1] == "/" {
                depth = (depth - 1).max(0);
                if let Some(title) = title_depth {
                    if depth < title {
                        values.insert("name".into(), text::trimmed(&title_parts.concat()).to_string());
                    } else {
                        title_parts.push(Self::unescape(&token[4]));
                    }
                }
                if title_depth.is_some_and(|t| depth < t) {
                    title_depth = None;
                }
                if ignored_depth.is_some_and(|i| depth < i) {
                    ignored_depth = None;
                }
                if product_depth.is_some_and(|p| depth < p) {
                    break;
                }
                continue;
            }
            let attrs = Self::attributes(&token[3]);
            let is_void = VOID_TAGS.contains(&tag.as_str()) || token[3].ends_with('/');
            if !is_void {
                depth += 1;
            }
            if product_depth.is_none()
                && attrs.get("itemtype").is_some_and(|t| {
                    t.split(' ').any(|w| w == "https://schema.org/Product" || w == "http://schema.org/Product")
                })
            {
                product_depth = Some(depth);
            }
            if product_depth.is_none() || ignored_depth.is_some() {
                continue;
            }
            if let Some(item_type) = attrs.get("itemtype")
                && Some(depth) != product_depth
                && !item_type.ends_with("/Offer")
                && !item_type.ends_with("/AggregateOffer")
            {
                if !is_void {
                    ignored_depth = Some(depth);
                }
                continue;
            }
            if title_depth.is_some() {
                title_parts.push(Self::unescape(&token[4]));
            }
            let Some(props) = attrs.get("itemprop") else { continue };
            for prop in props.split(' ').filter(|p| !p.is_empty()) {
                if !["name", "price", "priceCurrency", "image"].contains(&prop) || values.contains_key(prop) {
                    continue;
                }
                let value = attrs
                    .get("content")
                    .or_else(|| attrs.get("src"))
                    .or_else(|| attrs.get("href"))
                    .unwrap_or(&token[4]);
                if prop == "name" && !attrs.contains_key("content") && !is_void {
                    title_depth = Some(depth);
                    title_parts = vec![Self::unescape(&token[4])];
                }
                values.insert(prop.to_string(), text::trimmed(&Self::unescape(value)).to_string());
            }
        }
        if title_depth.is_some() {
            values.insert("name".into(), text::trimmed(&title_parts.concat()).to_string());
        }
        let get = |key: &str| values.get(key).map(String::as_str);
        Self::metadata(get("name"), get("price"), get("priceCurrency"), get("image"), page_url)
    }

    fn attributes(source: &str) -> HashMap<String, String> {
        let mut result = HashMap::new();
        for found in matches(&ATTRIBUTE, source) {
            let value = found[2..=4].iter().find(|v| !v.is_empty()).cloned().unwrap_or_default();
            result.insert(text::lowercased(&found[1]), value);
        }
        result
    }

    fn unescape(source: &str) -> String {
        let mut result = source.to_string();
        for (name, value) in [("quot", "\""), ("apos", "'"), ("lt", "<"), ("gt", ">"), ("nbsp", " ")] {
            result = result.replace(&format!("&{name};"), value);
        }
        for found in matches(&NUMERIC_ENTITY, &result).into_iter().rev() {
            let digits = &found[1];
            let number = match digits.strip_prefix('x') {
                Some(hex) => u32::from_str_radix(hex, 16).ok(),
                None => digits.parse::<u32>().ok(),
            };
            if let Some(scalar) = number.and_then(char::from_u32) {
                result = result.replace(&found[0], &scalar.to_string());
            }
        }
        result.replace("&amp;", "&")
    }

    fn objects(node: &Value) -> Vec<&serde_json::Map<String, Value>> {
        match node {
            Value::Object(map) => vec![map],
            Value::Array(values) => values.iter().flat_map(Self::objects).collect(),
            _ => Vec::new(),
        }
    }

    /// A string as it is; a number as Foundation's `NSDecimalNumber` writes it, exactly.
    fn text(node: &Value) -> Option<String> {
        match node {
            Value::String(value) => Some(value.clone()),
            Value::Number(number) => {
                decimal_math::foundation_decimal(&number.to_string()).map(|d| d.normalize().to_string())
            }
            _ => None,
        }
    }

    fn texts(node: &Value) -> Vec<String> {
        match node {
            Value::Array(values) => values.iter().filter_map(Self::text).collect(),
            other => Self::text(other).into_iter().collect(),
        }
    }

    fn image(node: &Value) -> Option<String> {
        match node {
            Value::Array(values) => values.first().and_then(Self::image),
            Value::Object(map) => {
                map.get("url").and_then(Self::text).or_else(|| map.get("contentUrl").and_then(Self::text))
            }
            other => Self::text(other),
        }
    }

    fn product(node: &Value) -> Option<&serde_json::Map<String, Value>> {
        for object in Self::objects(node) {
            let is_product = object.get("@type").is_some_and(|t| {
                Self::texts(t)
                    .iter()
                    .any(|v| v == "Product" || v == "https://schema.org/Product" || v == "http://schema.org/Product")
            });
            if is_product {
                return Some(object);
            }
            if let Some(graph) = object.get("@graph")
                && let Some(found) = Self::product(graph)
            {
                return Some(found);
            }
        }
        None
    }
}

/// Web addresses as `URL(string:relativeTo:).absoluteURL` makes them: a reference resolved
/// against the page (RFC 3986), characters an address cannot hold percent-encoded.
mod page_address {
    pub struct Parts<'a> {
        pub scheme: &'a str,
        pub host: Option<&'a str>,
        pub has_user: bool,
        authority: Option<&'a str>,
        path: &'a str,
        query: Option<&'a str>,
    }

    fn scheme_end(address: &str) -> Option<usize> {
        let colon = address.find(':')?;
        let scheme = &address[..colon];
        let mut chars = scheme.chars();
        let first = chars.next()?;
        (first.is_ascii_alphabetic() && chars.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))).then_some(colon)
    }

    impl<'a> Parts<'a> {
        pub fn of(address: &'a str) -> Option<Parts<'a>> {
            let colon = scheme_end(address)?;
            let scheme = &address[..colon];
            let rest = &address[colon + 1..];
            let rest = rest.split('#').next().unwrap_or("");
            let (rest, query) = match rest.find('?') {
                Some(q) => (&rest[..q], Some(&rest[q + 1..])),
                None => (rest, None),
            };
            let (authority, path) = match rest.strip_prefix("//") {
                Some(after) => {
                    let end = after.find('/').unwrap_or(after.len());
                    (Some(&after[..end]), &after[end..])
                }
                None => (None, rest),
            };
            let (has_user, host) = match authority {
                Some(authority) => {
                    let (user, host_port) = match authority.rfind('@') {
                        Some(at) => (true, &authority[at + 1..]),
                        None => (false, authority),
                    };
                    let host = match host_port.strip_prefix('[') {
                        Some(v6) => v6.split(']').next().unwrap_or(""),
                        None => host_port.split(':').next().unwrap_or(""),
                    };
                    (user, Some(host))
                }
                None => (false, None),
            };
            Some(Parts { scheme, host, has_user, authority, path, query })
        }
    }

    /// Characters an address may hold as they are; the rest is percent-encoded.
    fn encoded(address: &str) -> String {
        let mut out = String::with_capacity(address.len());
        for c in address.chars() {
            if c.is_ascii_alphanumeric() || "-._~:/?#[]@!$&'()*+,;=%".contains(c) {
                out.push(c);
            } else {
                let mut buffer = [0u8; 4];
                for byte in c.encode_utf8(&mut buffer).bytes() {
                    out.push_str(&format!("%{byte:02X}"));
                }
            }
        }
        out
    }

    fn remove_dot_segments(path: &str) -> String {
        let mut output: Vec<&str> = Vec::new();
        let absolute = path.starts_with('/');
        let segments: Vec<&str> = path.split('/').collect();
        let last = segments.len().saturating_sub(1);
        let mut trailing = false;
        for (index, segment) in segments.iter().enumerate() {
            match *segment {
                "." => trailing = index == last,
                ".." => {
                    if output.len() > usize::from(absolute) {
                        output.pop();
                    }
                    trailing = index == last;
                }
                other => {
                    output.push(other);
                    trailing = false;
                }
            }
        }
        let mut joined = output.join("/");
        if absolute && !joined.starts_with('/') {
            joined.insert(0, '/');
        }
        if trailing && !joined.ends_with('/') {
            joined.push('/');
        }
        joined
    }

    pub fn resolve(reference: &str, base: &str) -> Option<String> {
        let reference = encoded(reference);
        if scheme_end(&reference).is_some() {
            return Some(reference);
        }
        let base_parts = Parts::of(base)?;
        let authority = base_parts.authority.map(|a| format!("//{a}")).unwrap_or_default();
        let (reference, fragment) = match reference.find('#') {
            Some(f) => (&reference[..f], Some(&reference[f..])),
            None => (reference.as_str(), None),
        };
        let resolved = if let Some(network) = reference.strip_prefix("//") {
            format!("{}://{network}", base_parts.scheme)
        } else if reference.is_empty() {
            let query = base_parts.query.map(|q| format!("?{q}")).unwrap_or_default();
            format!("{}:{authority}{}{query}", base_parts.scheme, base_parts.path)
        } else {
            let (path, query) = match reference.find('?') {
                Some(q) => (&reference[..q], &reference[q..]),
                None => (reference, ""),
            };
            let merged = if path.is_empty() {
                base_parts.path.to_string()
            } else if path.starts_with('/') {
                path.to_string()
            } else if base_parts.authority.is_some() && base_parts.path.is_empty() {
                format!("/{path}")
            } else {
                let directory = base_parts.path.rfind('/').map_or("", |slash| &base_parts.path[..=slash]);
                format!("{directory}{path}")
            };
            let query = if path.is_empty() && query.is_empty() {
                base_parts.query.map(|q| format!("?{q}")).unwrap_or_default()
            } else {
                query.to_string()
            };
            format!("{}:{authority}{}{query}", base_parts.scheme, remove_dot_segments(&merged))
        };
        Some(resolved + fragment.unwrap_or(""))
    }
}
