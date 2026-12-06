#[tokio::test]
#[ignore = "exercise live Yahoo Finance API"]
async fn live_fundamentals_smoke() {
    // Mirrors the live/record pattern used elsewhere
    if !crate::common::live_or_record_enabled() {
        return;
    }

    let client = yfinance_rs::YfClient::builder().build().unwrap();

    // Use distinct symbols to avoid fixture clobbering since endpoint name is the same
    // ("fundamentals_api_<SYMBOL>.json")
    // income (quarterly)
    {
        let t = yfinance_rs::Ticker::new(&client, "AAPL");
        let _ = t.quarterly_income_stmt(None).await.unwrap();
    }
    // balance (annual)
    {
        let t = yfinance_rs::Ticker::new(&client, "MSFT");
        let _ = t.balance_sheet(None).await.unwrap();
    }
    // cashflow (annual)
    {
        let t = yfinance_rs::Ticker::new(&client, "GOOGL");
        let _ = t.cashflow(None).await.unwrap();
    }
    // earnings
    {
        let t = yfinance_rs::Ticker::new(&client, "AMZN");
        let _ = t.earnings(None).await.unwrap();
    }
    // calendar
    {
        let t = yfinance_rs::Ticker::new(&client, "META");
        let _ = t.calendar().await.unwrap();
    }

    if !crate::common::is_recording() {
        // If not recording, at least assert we got *some* data from live
        // (No strict expectations; shapes vary by company)
        let t = yfinance_rs::Ticker::new(&client, "AAPL");
        let income = t.quarterly_income_stmt(None).await.unwrap();
        assert!(!income.is_empty());
    }

    if !crate::common::is_recording() {
        let t = yfinance_rs::Ticker::new(&client, "MSFT");
        let balance_sheet = t.balance_sheet(None).await.unwrap();
        assert!(!balance_sheet.is_empty());
        assert!(balance_sheet[0].shares_outstanding.is_some());
    }
}

#[tokio::test]
#[ignore = "exercise live Yahoo Finance API"]
async fn live_fundamentals_for_record() {
    // Only run when actually recording; this populates fixtures for offline tests.
    if !crate::common::is_recording() {
        return;
    }

    let client = yfinance_rs::YfClient::builder().build().unwrap();

    let t1 = yfinance_rs::Ticker::new(&client, "AAPL");
    let _ = t1.income_stmt(None).await;
    let _ = t1.quarterly_income_stmt(None).await;

    let t2 = yfinance_rs::Ticker::new(&client, "MSFT");
    let _ = t2.balance_sheet(None).await;
    let _ = t2.quarterly_balance_sheet(None).await;

    let t3 = yfinance_rs::Ticker::new(&client, "GOOGL");
    let _ = t3.cashflow(None).await;
    let _ = t3.quarterly_cashflow(None).await;

    let t4 = yfinance_rs::Ticker::new(&client, "AMZN");
    let _ = t4.earnings(None).await;

    let t5 = yfinance_rs::Ticker::new(&client, "META");
    let _ = t5.calendar().await;

    // Also record annual income statement for TSCO.L used by currency inference offline test
    let t6 = yfinance_rs::Ticker::new(&client, "TSCO.L");
    let _ = t6.income_stmt(None).await;

    // GOOG's normalized income differs from its net income (investment gains), so its
    // income statements show `NormalizedIncome` is mapped on its own.
    let t7 = yfinance_rs::Ticker::new(&client, "GOOG");
    let _ = t7.income_stmt(None).await;
    let _ = t7.quarterly_income_stmt(None).await;
    // GOOG's cash and short-term investments are several times its cash, so its balance
    // sheets show `CashCashEquivalentsAndShortTermInvestments` is mapped on its own.
    let _ = t7.balance_sheet(None).await;
    let _ = t7.quarterly_balance_sheet(None).await;
}

#[tokio::test]
#[ignore = "exercise live Yahoo Finance API"]
async fn live_ttm_statements_for_record() {
    if !crate::common::is_recording() {
        return;
    }

    let client = yfinance_rs::YfClient::builder().build().unwrap();

    let goog = yfinance_rs::Ticker::new(&client, "GOOG");
    let _ = goog.ttm_income_stmt().await;
    let _ = goog.ttm_cashflow().await;

    // AMZN's quarterly series lack a quarter that its trailing series cover.
    let amzn = yfinance_rs::Ticker::new(&client, "AMZN");
    let _ = amzn.ttm_income_stmt().await;
}
