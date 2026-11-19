//! Product metadata from a single synthetic page.
#![allow(non_snake_case)]

use core_kit::model::Wish;
use core_kit::{AmountE4, CurrencyCode, DateOnly};
use core_parse::product_page_parser::ProductPageParser;

const PAGE: &str = "https://shop.example/products/item";

#[test]
fn openGraphAcceptsAttributeOrderEntitiesAndExactMoney() {
    let result = ProductPageParser::parse(
        "<meta content='Camera &amp; lens' property='og:title'>\n<meta property=\"product:price:amount\" content=\"1234.5678\">\n<meta content='USD' property='product:price:currency'>\n<meta property='og:image' content='/pictures/camera.jpg'>",
        PAGE,
    )
    .unwrap();
    assert_eq!(result.name.as_deref(), Some("Camera & lens"));
    assert_eq!(result.price_e4, Some(AmountE4::new(12_345_678)));
    assert_eq!(result.currency, Some(CurrencyCode::new("USD")));
    assert_eq!(result.image_url.as_deref(), Some("https://shop.example/pictures/camera.jpg"));
}

#[test]
fn productInGraphTakesItsOwnOfferAndIgnoresOtherEntities() {
    let result = ProductPageParser::parse(
        r#"<script type="application/ld+json">{"@graph":[
  {"@type":"Organization","name":"Not a product","price":1},
  {"@type":["Thing","Product"],"name":"Desk","image":["../desk.jpg"],
    "offers":{"@type":"Offer","price":"999.99","priceCurrency":"EUR"}}
]}</script>"#,
        PAGE,
    )
    .unwrap();
    assert_eq!(result.name.as_deref(), Some("Desk"));
    assert_eq!(result.price_e4, Some(AmountE4::new(9_999_900)));
    assert_eq!(result.currency, Some(CurrencyCode::new("EUR")));
    assert_eq!(result.image_url.as_deref(), Some("https://shop.example/desk.jpg"));
}

#[test]
fn microdataProductAndNestedOffer() {
    let result = ProductPageParser::parse(
        r#"<div itemscope itemtype="https://schema.org/Product">
  <span itemprop="name">Red &quot;chair&quot;</span>
  <img itemprop="image" src="/chair.png">
  <div itemprop="offers" itemscope itemtype="https://schema.org/Offer">
    <meta itemprop="price" content="42.10"><meta itemprop="priceCurrency" content="RUB">
  </div>
</div>"#,
        PAGE,
    )
    .unwrap();
    assert_eq!(result.name.as_deref(), Some("Red \"chair\""));
    assert_eq!(result.price_e4, Some(AmountE4::new(421_000)));
    assert_eq!(result.currency, Some(CurrencyCode::rub()));
}

#[test]
fn malformedOrUnrelatedPageDoesNotSupplyGuesses() {
    assert_eq!(ProductPageParser::parse("<title>Shop</title><script>broken</script>", PAGE), None);
    assert_eq!(ProductPageParser::parse("<script type='application/ld+json'>{broken}</script>", PAGE), None);
}

#[test]
fn invalidMoneyAndUnsafeImageDoNotEraseValidFields() {
    let result = ProductPageParser::parse(
        "<meta property='og:title' content='Safe'>\n<meta property='product:price:amount' content='-12'>\n<meta property='product:price:currency' content='???'>\n<meta property='og:image' content='javascript:alert(1)'>",
        PAGE,
    )
    .unwrap();
    assert_eq!(result.name.as_deref(), Some("Safe"));
    assert_eq!(result.price_e4, None);
    assert_eq!(result.currency, None);
    assert_eq!(result.image_url, None);
}

#[test]
fn priceWithoutCurrencyIsNotAppliedInAnotherCurrency() {
    let result = ProductPageParser::parse(
        "<meta property='og:title' content='New name'>\n<meta property='product:price:amount' content='10'>",
        PAGE,
    )
    .unwrap();
    let original = Wish {
        name: "Old".into(),
        price_e4: Some(AmountE4::whole(50)),
        currency: CurrencyCode::rub(),
        url: Some(PAGE.into()),
        created_on: DateOnly::new(2026, 11, 11),
        ..Wish::default()
    };
    let updated = result.applying(&original);
    assert_eq!(updated.name, "New name");
    assert_eq!(updated.price_e4, original.price_e4);
    assert_eq!(updated.currency, CurrencyCode::rub());
    assert_eq!(updated.url, original.url);
}

#[test]
fn numericJSONPricesRemainExactBeyondBinaryIntegerPrecision() {
    let result = ProductPageParser::parse(
        r#"<script type='application/ld+json'>{"@type":"Product","name":"Exact",
  "offers":{"price":900719925474.0991,"priceCurrency":"USD"}}</script>"#,
        PAGE,
    )
    .unwrap();
    assert_eq!(result.price_e4.map(|p| p.raw), Some(9_007_199_254_740_991));
}

#[test]
fn commentsAndScriptTextCannotSupplyOpenGraphMetadata() {
    let result = ProductPageParser::parse(
        "<!-- <meta property='og:title' content='Comment'> -->\n<script>let fake = \"<meta property='og:title' content='Script'>\";</script>",
        PAGE,
    );
    assert_eq!(result, None);
}

#[test]
fn microdataKeepsNestedTitleTextAndIgnoresBrandNames() {
    let result = ProductPageParser::parse(
        "<div itemscope itemtype='https://schema.org/Product'>\n  <div itemprop='brand' itemscope itemtype='https://schema.org/Brand'>\n    <span itemprop='name'>Other name</span>\n  </div>\n  <h1 itemprop='name'><span>Desk</span> &amp; <b>chair</b></h1>\n  <meta itemprop='price' content='10'><meta itemprop='priceCurrency' content='USD'>\n</div>\n<div itemscope itemtype='https://schema.org/Product'><meta itemprop='name' content='Other'></div>",
        PAGE,
    )
    .unwrap();
    assert_eq!(result.name.as_deref(), Some("Desk & chair"));
}
