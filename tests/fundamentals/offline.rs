use httpmock::Method::GET;
use httpmock::MockServer;
use paft::domain::ReportingPeriod;
use paft::fundamentals::statements::{BalanceSheetRow, CashflowRow, IncomeStatementRow};
use paft::money::{Currency, IsoCurrency, Money, QuantityAmount};
use url::Url;
use yfinance_rs::core::conversions::{decimal_from_f64, i64_to_date, money_from_f64, money_to_f64};
use yfinance_rs::{FundamentalsBuilder, Ticker, YfClient};

fn fixture(endpoint: &str, symbol: &str) -> String {
    crate::common::fixture(endpoint, symbol, "json")
}

/* ------------- income statement (quarterly) ------------- */

#[tokio::test]
async fn offline_income_quarterly_uses_recorded_fixture() {
    // Use AAPL for incomeStatementHistoryQuarterly (record first)
    let sym = "AAPL";
    let server = MockServer::start();

    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_exists("type")
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(fixture("timeseries_income_statement_quarterly", sym));
    });

    let client = YfClient::builder()
        .base_timeseries(
            Url::parse(&format!(
                "{}/ws/fundamentals-timeseries/v1/finance/timeseries/",
                server.base_url()
            ))
            .unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let response = FundamentalsBuilder::new(&client, sym)
        .income_statement_with_diagnostics(true, None)
        .await
        .unwrap();

    mock.assert();
    assert!(response.diagnostics.is_empty());
    let rows = response.data;
    assert!(!rows.is_empty(), "record with YF_RECORD=1 first");
}

async fn assert_offline_income_maps_net_income_from_continuing_operations(
    sym: &str,
    quarterly: bool,
) {
    let prefix = if quarterly { "quarterly" } else { "annual" };
    let body = fixture(&format!("timeseries_income_statement_{prefix}"), sym);
    let expected = fixture_series_newest_first(&body, prefix, "NetIncomeFromContinuingOperations");
    assert!(
        !expected.is_empty(),
        "fixture lacks {prefix}NetIncomeFromContinuingOperations; record with YF_RECORD=1 first"
    );

    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_includes("type", format!("{prefix}NetIncomeFromContinuingOperations"))
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(&body);
    });

    let client = YfClient::builder()
        .base_timeseries(
            Url::parse(&format!(
                "{}/ws/fundamentals-timeseries/v1/finance/timeseries/",
                server.base_url()
            ))
            .unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let response = FundamentalsBuilder::new(&client, sym)
        .income_statement_with_diagnostics(quarterly, None)
        .await
        .unwrap();

    mock.assert();
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let rows: Vec<IncomeStatementRow> = response.data;
    let actual: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| {
            Some((
                r.period.clone(),
                r.net_income_from_continuing_operations.clone()?,
            ))
        })
        .collect();
    assert_eq!(actual, expected);

    // Other new paft income statement fields are not fetched yet.
    for row in &rows {
        assert_eq!(row.research_and_development, None);
        assert_eq!(row.selling_general_and_administrative, None);
        assert_eq!(row.operating_expenses, None);
        assert_eq!(row.interest_income, None);
        assert_eq!(row.ebitda, None);
        assert_eq!(row.pretax_income, None);
        assert_eq!(row.net_income_common_stockholders, None);
        assert_eq!(row.basic_eps, None);
        assert_eq!(row.diluted_eps, None);
        assert_eq!(row.basic_average_shares, None);
    }
}

#[tokio::test]
async fn offline_income_annual_maps_net_income_from_continuing_operations() {
    assert_offline_income_maps_net_income_from_continuing_operations("AAPL", false).await;
}

#[tokio::test]
async fn offline_income_quarterly_maps_net_income_from_continuing_operations() {
    assert_offline_income_maps_net_income_from_continuing_operations("AAPL", true).await;
}

async fn assert_offline_income_maps_normalized_income_and_diluted_average_shares(
    sym: &str,
    quarterly: bool,
) {
    let prefix = if quarterly { "quarterly" } else { "annual" };
    let body = fixture(&format!("timeseries_income_statement_{prefix}"), sym);
    let expected_normalized = fixture_series_newest_first(&body, prefix, "NormalizedIncome");
    let expected_shares =
        fixture_quantity_series_newest_first(&body, prefix, "DilutedAverageShares");
    assert!(
        !expected_normalized.is_empty() && !expected_shares.is_empty(),
        "fixture lacks {prefix}NormalizedIncome or {prefix}DilutedAverageShares; record with YF_RECORD=1 first"
    );
    // The fixture must tell normalized income apart from net income, or a mapping onto the
    // wrong field would pass.
    assert_ne!(
        expected_normalized,
        fixture_series_newest_first(&body, prefix, "NetIncome")
    );

    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_includes("type", format!("{prefix}NormalizedIncome"))
            .query_param_includes("type", format!("{prefix}DilutedAverageShares"))
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(&body);
    });

    let client = YfClient::builder()
        .base_timeseries(
            Url::parse(&format!(
                "{}/ws/fundamentals-timeseries/v1/finance/timeseries/",
                server.base_url()
            ))
            .unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let response = FundamentalsBuilder::new(&client, sym)
        .income_statement_with_diagnostics(quarterly, None)
        .await
        .unwrap();

    mock.assert();
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let rows: Vec<IncomeStatementRow> = response.data;
    let actual_normalized: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.normalized_net_income.clone()?)))
        .collect();
    assert_eq!(actual_normalized, expected_normalized);
    let actual_shares: Vec<(ReportingPeriod, QuantityAmount)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.diluted_average_shares.clone()?)))
        .collect();
    assert_eq!(actual_shares, expected_shares);
}

#[tokio::test]
async fn offline_income_annual_maps_normalized_income_and_diluted_average_shares() {
    assert_offline_income_maps_normalized_income_and_diluted_average_shares("GOOG", false).await;
}

#[tokio::test]
async fn offline_income_quarterly_maps_normalized_income_and_diluted_average_shares() {
    assert_offline_income_maps_normalized_income_and_diluted_average_shares("GOOG", true).await;
}

async fn assert_offline_income_maps_cost_of_revenue_and_ebit(sym: &str, quarterly: bool) {
    let prefix = if quarterly { "quarterly" } else { "annual" };
    let body = fixture(&format!("timeseries_income_statement_{prefix}"), sym);
    let expected_cost_of_revenue = fixture_series_newest_first(&body, prefix, "CostOfRevenue");
    let expected_ebit = fixture_series_newest_first(&body, prefix, "EBIT");
    assert!(
        !expected_cost_of_revenue.is_empty() && !expected_ebit.is_empty(),
        "fixture lacks {prefix}CostOfRevenue or {prefix}EBIT; record with YF_RECORD=1 first"
    );
    // The fixture must tell these fields apart from their neighbours, or a mapping from the
    // wrong Yahoo field would pass.
    assert_ne!(
        expected_cost_of_revenue,
        fixture_series_newest_first(&body, prefix, "GrossProfit")
    );
    assert_ne!(
        expected_ebit,
        fixture_series_newest_first(&body, prefix, "OperatingIncome")
    );

    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_includes("type", format!("{prefix}CostOfRevenue"))
            .query_param_includes("type", format!("{prefix}EBIT"))
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(&body);
    });

    let response = FundamentalsBuilder::new(&timeseries_client(&server), sym)
        .income_statement_with_diagnostics(quarterly, None)
        .await
        .unwrap();

    mock.assert();
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let rows: Vec<IncomeStatementRow> = response.data;
    let actual_cost_of_revenue: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.cost_of_revenue.clone()?)))
        .collect();
    assert_eq!(actual_cost_of_revenue, expected_cost_of_revenue);
    let actual_ebit: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.ebit.clone()?)))
        .collect();
    assert_eq!(actual_ebit, expected_ebit);
}

#[tokio::test]
async fn offline_income_annual_maps_cost_of_revenue_and_ebit() {
    assert_offline_income_maps_cost_of_revenue_and_ebit("GOOG", false).await;
}

#[tokio::test]
async fn offline_income_quarterly_maps_cost_of_revenue_and_ebit() {
    assert_offline_income_maps_cost_of_revenue_and_ebit("GOOG", true).await;
}

/* ---------------- balance sheet (annual) ---------------- */

#[tokio::test]
async fn offline_balance_sheet_annual_uses_recorded_fixture() {
    let sym = "MSFT";
    let server = MockServer::start();

    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_exists("type")
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(fixture("timeseries_balance_sheet_annual", sym));
    });

    let client = YfClient::builder()
        .base_timeseries(
            Url::parse(&format!(
                "{}/ws/fundamentals-timeseries/v1/finance/timeseries/",
                server.base_url()
            ))
            .unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let t = Ticker::new(&client, sym);
    let rows = t.balance_sheet(None).await.unwrap();

    mock.assert();
    assert!(!rows.is_empty(), "record with YF_RECORD=1 first");
}

/// `(period, value)` points of `{prefix}{field}` in a fixture,
/// newest first like statement rows.
fn fixture_series_newest_first(
    body: &str,
    prefix: &str,
    field: &str,
) -> Vec<(ReportingPeriod, Money)> {
    fixture_points_newest_first(body, prefix, field)
        .into_iter()
        .map(|(period, value)| {
            let money =
                money_from_f64(value, Currency::Iso(IsoCurrency::USD)).expect("fixture value");
            (period, money)
        })
        .collect()
}

/// Like [`fixture_series_newest_first`], for share counts.
fn fixture_quantity_series_newest_first(
    body: &str,
    prefix: &str,
    field: &str,
) -> Vec<(ReportingPeriod, QuantityAmount)> {
    fixture_points_newest_first(body, prefix, field)
        .into_iter()
        .map(|(period, value)| {
            let decimal = decimal_from_f64(value).expect("fixture value");
            let quantity =
                QuantityAmount::from_decimal(decimal).expect("non-negative fixture value");
            (period, quantity)
        })
        .collect()
}

fn fixture_points_newest_first(
    body: &str,
    prefix: &str,
    field: &str,
) -> Vec<(ReportingPeriod, f64)> {
    let key = format!("{prefix}{field}");
    let raw: serde_json::Value = serde_json::from_str(body).unwrap();
    let mut points: Vec<(i64, f64)> = raw["timeseries"]["result"]
        .as_array()
        .expect("timeseries fixture should contain results")
        .iter()
        .filter_map(|item| Some((item["timestamp"].as_array()?, item[&key].as_array()?)))
        .flat_map(|(timestamps, values)| {
            timestamps.iter().zip(values).filter_map(|(ts, value)| {
                Some((ts.as_i64()?, value["reportedValue"]["raw"].as_f64()?))
            })
        })
        .collect();
    points.sort_by_key(|(ts, _)| std::cmp::Reverse(*ts));
    points
        .into_iter()
        .map(|(ts, value)| {
            let period = ReportingPeriod::date(i64_to_date(ts).expect("fixture timestamp"))
                .expect("fixture period");
            (period, value)
        })
        .collect()
}

async fn assert_offline_balance_sheet_maps_current_debt(sym: &str, quarterly: bool) {
    let prefix = if quarterly { "quarterly" } else { "annual" };
    let body = fixture(&format!("timeseries_balance_sheet_{prefix}"), sym);
    let expected = fixture_series_newest_first(&body, prefix, "CurrentDebt");
    assert!(
        !expected.is_empty(),
        "fixture lacks {prefix}CurrentDebt; record with YF_RECORD=1 first"
    );

    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_includes("type", format!("{prefix}CurrentDebt"))
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(&body);
    });

    let client = YfClient::builder()
        .base_timeseries(
            Url::parse(&format!(
                "{}/ws/fundamentals-timeseries/v1/finance/timeseries/",
                server.base_url()
            ))
            .unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let response = FundamentalsBuilder::new(&client, sym)
        .balance_sheet_with_diagnostics(quarterly, None)
        .await
        .unwrap();

    mock.assert();
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let rows: Vec<BalanceSheetRow> = response.data;
    let actual: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.current_debt.clone()?)))
        .collect();
    assert_eq!(actual, expected);

    // Other new paft balance sheet fields are not fetched yet.
    for row in &rows {
        assert_eq!(row.other_current_assets, None);
        assert_eq!(row.other_current_liabilities, None);
        assert_eq!(row.retained_earnings, None);
        assert_eq!(row.common_stock, None);
        assert_eq!(row.treasury_stock, None);
        assert_eq!(row.minority_interest, None);
        assert_eq!(row.working_capital, None);
        assert_eq!(row.tangible_book_value, None);
    }
}

#[tokio::test]
async fn offline_balance_sheet_annual_maps_current_debt() {
    assert_offline_balance_sheet_maps_current_debt("MSFT", false).await;
}

#[tokio::test]
async fn offline_balance_sheet_quarterly_maps_current_debt() {
    assert_offline_balance_sheet_maps_current_debt("MSFT", true).await;
}

async fn assert_offline_balance_sheet_maps_total_debt_and_cash_and_short_term_investments(
    sym: &str,
    quarterly: bool,
) {
    let prefix = if quarterly { "quarterly" } else { "annual" };
    let body = fixture(&format!("timeseries_balance_sheet_{prefix}"), sym);
    let expected_total_debt = fixture_series_newest_first(&body, prefix, "TotalDebt");
    let expected_cash_and_sti =
        fixture_series_newest_first(&body, prefix, "CashCashEquivalentsAndShortTermInvestments");
    assert!(
        !expected_total_debt.is_empty() && !expected_cash_and_sti.is_empty(),
        "fixture lacks {prefix}TotalDebt or {prefix}CashCashEquivalentsAndShortTermInvestments; record with YF_RECORD=1 first"
    );
    // The fixture must tell these fields apart from their neighbours, or a mapping from the
    // wrong Yahoo field would pass.
    assert_ne!(
        expected_total_debt,
        fixture_series_newest_first(&body, prefix, "LongTermDebt")
    );
    assert_ne!(
        expected_cash_and_sti,
        fixture_series_newest_first(&body, prefix, "CashAndCashEquivalents")
    );

    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_includes("type", format!("{prefix}TotalDebt"))
            .query_param_includes(
                "type",
                format!("{prefix}CashCashEquivalentsAndShortTermInvestments"),
            )
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(&body);
    });

    let response = FundamentalsBuilder::new(&timeseries_client(&server), sym)
        .balance_sheet_with_diagnostics(quarterly, None)
        .await
        .unwrap();

    mock.assert();
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let rows: Vec<BalanceSheetRow> = response.data;
    let actual_total_debt: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.total_debt.clone()?)))
        .collect();
    assert_eq!(actual_total_debt, expected_total_debt);
    let actual_cash_and_sti: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.cash_and_short_term_investments.clone()?)))
        .collect();
    assert_eq!(actual_cash_and_sti, expected_cash_and_sti);
}

#[tokio::test]
async fn offline_balance_sheet_annual_maps_total_debt_and_cash_and_short_term_investments() {
    assert_offline_balance_sheet_maps_total_debt_and_cash_and_short_term_investments("GOOG", false)
        .await;
}

#[tokio::test]
async fn offline_balance_sheet_quarterly_maps_total_debt_and_cash_and_short_term_investments() {
    assert_offline_balance_sheet_maps_total_debt_and_cash_and_short_term_investments("GOOG", true)
        .await;
}

/* ---------------- cashflow (annual) ---------------- */

#[tokio::test]
async fn offline_cashflow_annual_uses_recorded_fixture() {
    let sym = "GOOGL";
    let server = MockServer::start();

    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_exists("type")
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(fixture("timeseries_cash_flow_annual", sym));
    });

    let client = YfClient::builder()
        .base_timeseries(
            Url::parse(&format!(
                "{}/ws/fundamentals-timeseries/v1/finance/timeseries/",
                server.base_url()
            ))
            .unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let t = Ticker::new(&client, sym);
    let rows = t.cashflow(None).await.unwrap();

    mock.assert();
    assert!(!rows.is_empty(), "record with YF_RECORD=1 first");
}

async fn assert_offline_cashflow_maps_cash_dividends_paid(sym: &str, quarterly: bool) {
    let prefix = if quarterly { "quarterly" } else { "annual" };
    let body = fixture(&format!("timeseries_cash_flow_{prefix}"), sym);
    let expected = fixture_series_newest_first(&body, prefix, "CashDividendsPaid");
    assert!(
        !expected.is_empty(),
        "fixture lacks {prefix}CashDividendsPaid; record with YF_RECORD=1 first"
    );

    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_includes("type", format!("{prefix}CashDividendsPaid"))
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(&body);
    });

    let client = YfClient::builder()
        .base_timeseries(
            Url::parse(&format!(
                "{}/ws/fundamentals-timeseries/v1/finance/timeseries/",
                server.base_url()
            ))
            .unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let response = FundamentalsBuilder::new(&client, sym)
        .cashflow_with_diagnostics(quarterly, None)
        .await
        .unwrap();

    mock.assert();
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let rows: Vec<CashflowRow> = response.data;
    let actual: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.cash_dividends_paid.clone()?)))
        .collect();
    assert_eq!(actual, expected);

    // paft's sign convention: dividends paid out are negative.
    for (period, paid) in &actual {
        assert!(
            money_to_f64(paid) <= 0.0,
            "{period}: expected non-positive cash_dividends_paid, got {paid}"
        );
    }
    assert!(
        actual.iter().any(|(_, paid)| money_to_f64(paid) < 0.0),
        "fixture should contain at least one dividend payment"
    );

    // Other new paft cash flow fields are not fetched yet.
    for row in &rows {
        assert_eq!(row.investing_cashflow, None);
        assert_eq!(row.financing_cashflow, None);
        assert_eq!(row.issuance_of_debt, None);
        assert_eq!(row.repayment_of_debt, None);
        assert_eq!(row.end_cash_position, None);
    }
}

#[tokio::test]
async fn offline_cashflow_annual_maps_cash_dividends_paid() {
    assert_offline_cashflow_maps_cash_dividends_paid("GOOGL", false).await;
}

#[tokio::test]
async fn offline_cashflow_quarterly_maps_cash_dividends_paid() {
    assert_offline_cashflow_maps_cash_dividends_paid("GOOGL", true).await;
}

async fn assert_offline_cashflow_maps_sbc_repurchases_and_working_capital(
    sym: &str,
    quarterly: bool,
) {
    let prefix = if quarterly { "quarterly" } else { "annual" };
    let body = fixture(&format!("timeseries_cash_flow_{prefix}"), sym);
    let expected_sbc = fixture_series_newest_first(&body, prefix, "StockBasedCompensation");
    let expected_repurchases =
        fixture_series_newest_first(&body, prefix, "RepurchaseOfCapitalStock");
    let expected_working_capital =
        fixture_series_newest_first(&body, prefix, "ChangeInWorkingCapital");
    assert!(
        !expected_sbc.is_empty()
            && !expected_repurchases.is_empty()
            && !expected_working_capital.is_empty(),
        "fixture lacks {prefix}StockBasedCompensation, {prefix}RepurchaseOfCapitalStock or {prefix}ChangeInWorkingCapital; record with YF_RECORD=1 first"
    );
    // Values keep Yahoo's signs. The fixture must hold a negative repurchase and working
    // capital changes of both signs, or a mapping that drops or flips signs would pass.
    assert!(
        expected_repurchases
            .iter()
            .any(|(_, value)| money_to_f64(value) < 0.0)
    );
    assert!(
        expected_working_capital
            .iter()
            .any(|(_, value)| money_to_f64(value) < 0.0)
    );
    assert!(
        expected_working_capital
            .iter()
            .any(|(_, value)| money_to_f64(value) > 0.0)
    );

    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            ))
            .query_param_includes("type", format!("{prefix}StockBasedCompensation"))
            .query_param_includes("type", format!("{prefix}RepurchaseOfCapitalStock"))
            .query_param_includes("type", format!("{prefix}ChangeInWorkingCapital"))
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(&body);
    });

    let response = FundamentalsBuilder::new(&timeseries_client(&server), sym)
        .cashflow_with_diagnostics(quarterly, None)
        .await
        .unwrap();

    mock.assert();
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let rows: Vec<CashflowRow> = response.data;
    let actual_sbc: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.stock_based_compensation.clone()?)))
        .collect();
    assert_eq!(actual_sbc, expected_sbc);
    let actual_repurchases: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.repurchase_of_capital_stock.clone()?)))
        .collect();
    assert_eq!(actual_repurchases, expected_repurchases);
    let actual_working_capital: Vec<(ReportingPeriod, Money)> = rows
        .iter()
        .filter_map(|r| Some((r.period.clone(), r.change_in_working_capital.clone()?)))
        .collect();
    assert_eq!(actual_working_capital, expected_working_capital);
}

#[tokio::test]
async fn offline_cashflow_annual_maps_sbc_repurchases_and_working_capital() {
    assert_offline_cashflow_maps_sbc_repurchases_and_working_capital("GOOGL", false).await;
}

#[tokio::test]
async fn offline_cashflow_quarterly_maps_sbc_repurchases_and_working_capital() {
    assert_offline_cashflow_maps_sbc_repurchases_and_working_capital("GOOGL", true).await;
}

/* ---------------- trailing twelve months ---------------- */

/// Answers `sym`'s trailing timeseries request only if it asks for every `trailing{field}`.
fn mock_trailing_timeseries<'a>(
    server: &'a MockServer,
    sym: &str,
    fields: &[&str],
    body: &str,
) -> httpmock::Mock<'a> {
    server.mock(|when, then| {
        let when = fields.iter().fold(
            when.method(GET).path(format!(
                "/ws/fundamentals-timeseries/v1/finance/timeseries/{sym}"
            )),
            |when, field| when.query_param_includes("type", format!("trailing{field}")),
        );
        when.query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(body);
    })
}

fn timeseries_client(server: &MockServer) -> YfClient {
    YfClient::builder()
        .base_timeseries(
            Url::parse(&format!(
                "{}/ws/fundamentals-timeseries/v1/finance/timeseries/",
                server.base_url()
            ))
            .unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap()
}

/// The newest `trailing{field}` point in a fixture. The fixtures hold more than one
/// trailing period, so a row from an older period would not match.
fn latest_trailing_point(body: &str, field: &str) -> (ReportingPeriod, Money) {
    let points = fixture_series_newest_first(body, "trailing", field);
    assert!(
        points.len() > 1,
        "fixture should hold several trailing{field} periods; record with YF_RECORD=1 first"
    );
    points.into_iter().next().unwrap()
}

async fn assert_offline_ttm_income_is_latest_trailing_row(sym: &str) {
    let body = fixture("timeseries_income_statement_trailing", sym);
    let (period, normalized) = latest_trailing_point(&body, "NormalizedIncome");
    let (revenue_period, revenue) = latest_trailing_point(&body, "TotalRevenue");
    assert_eq!(revenue_period, period);

    let server = MockServer::start();
    let mock = mock_trailing_timeseries(&server, sym, &["NormalizedIncome"], &body);

    let row = Ticker::new(&timeseries_client(&server), sym)
        .ttm_income_stmt()
        .await
        .unwrap()
        .expect("trailing row");

    mock.assert();
    assert_eq!(row.period, period);
    assert_eq!(row.normalized_net_income, Some(normalized));
    assert_eq!(row.total_revenue, Some(revenue));
}

#[tokio::test]
async fn offline_ttm_income_is_latest_trailing_row() {
    assert_offline_ttm_income_is_latest_trailing_row("GOOG").await;
}

#[tokio::test]
async fn offline_ttm_income_covers_a_quarter_missing_from_quarterly_data() {
    // AMZN's quarterly data has no 2026-06-30 quarter; Yahoo's trailing row still exists.
    assert_offline_ttm_income_is_latest_trailing_row("AMZN").await;
}

#[tokio::test]
async fn offline_ttm_cashflow_is_latest_trailing_row() {
    let sym = "GOOG";
    let body = fixture("timeseries_cash_flow_trailing", sym);
    let (period, free_cash_flow) = latest_trailing_point(&body, "FreeCashFlow");
    let (ocf_period, operating_cashflow) = latest_trailing_point(&body, "OperatingCashFlow");
    assert_eq!(ocf_period, period);

    let server = MockServer::start();
    let mock = mock_trailing_timeseries(&server, sym, &["FreeCashFlow"], &body);

    let row = Ticker::new(&timeseries_client(&server), sym)
        .ttm_cashflow()
        .await
        .unwrap()
        .expect("trailing row");

    mock.assert();
    assert_eq!(row.period, period);
    assert_eq!(row.free_cash_flow, Some(free_cash_flow));
    assert_eq!(row.operating_cashflow, Some(operating_cashflow));
}

#[tokio::test]
async fn offline_ttm_income_maps_cost_of_revenue_and_ebit() {
    let sym = "GOOG";
    let body = fixture("timeseries_income_statement_trailing", sym);
    let (period, cost_of_revenue) = latest_trailing_point(&body, "CostOfRevenue");
    let (ebit_period, ebit) = latest_trailing_point(&body, "EBIT");
    assert_eq!(ebit_period, period);

    let server = MockServer::start();
    let mock = mock_trailing_timeseries(&server, sym, &["CostOfRevenue", "EBIT"], &body);

    let row = Ticker::new(&timeseries_client(&server), sym)
        .ttm_income_stmt()
        .await
        .unwrap()
        .expect("trailing row");

    mock.assert();
    assert_eq!(row.period, period);
    assert_eq!(row.cost_of_revenue, Some(cost_of_revenue));
    assert_eq!(row.ebit, Some(ebit));
}

#[tokio::test]
async fn offline_ttm_cashflow_maps_sbc_repurchases_and_working_capital() {
    let sym = "GOOG";
    let body = fixture("timeseries_cash_flow_trailing", sym);
    let (period, sbc) = latest_trailing_point(&body, "StockBasedCompensation");
    let (repurchases_period, repurchases) =
        latest_trailing_point(&body, "RepurchaseOfCapitalStock");
    let (working_capital_period, working_capital) =
        latest_trailing_point(&body, "ChangeInWorkingCapital");
    assert_eq!(repurchases_period, period);
    assert_eq!(working_capital_period, period);

    let server = MockServer::start();
    let mock = mock_trailing_timeseries(
        &server,
        sym,
        &[
            "StockBasedCompensation",
            "RepurchaseOfCapitalStock",
            "ChangeInWorkingCapital",
        ],
        &body,
    );

    let row = Ticker::new(&timeseries_client(&server), sym)
        .ttm_cashflow()
        .await
        .unwrap()
        .expect("trailing row");

    mock.assert();
    assert_eq!(row.period, period);
    assert_eq!(row.stock_based_compensation, Some(sbc));
    assert_eq!(row.repurchase_of_capital_stock, Some(repurchases));
    assert_eq!(row.change_in_working_capital, Some(working_capital));
}

#[tokio::test]
async fn offline_ttm_statements_are_none_without_trailing_data() {
    let sym = "NOTTM";
    let body = r#"{"timeseries": {"result": [], "error": null}}"#;
    let server = MockServer::start();
    let income_mock = mock_trailing_timeseries(&server, sym, &["NormalizedIncome"], body);
    let cashflow_mock = mock_trailing_timeseries(&server, sym, &["FreeCashFlow"], body);
    let ticker = Ticker::new(&timeseries_client(&server), sym);

    assert_eq!(ticker.ttm_income_stmt().await.unwrap(), None);
    assert_eq!(ticker.ttm_cashflow().await.unwrap(), None);
    income_mock.assert();
    cashflow_mock.assert();
}

/* ---------------- earnings ---------------- */

#[tokio::test]
async fn offline_earnings_uses_recorded_fixture() {
    // Use AMZN for earnings (record first)
    let sym = "AMZN";
    let server = MockServer::start();

    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!("/v10/finance/quoteSummary/{sym}"))
            .query_param("modules", "earnings")
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(fixture("fundamentals_api_earnings", sym));
    });

    let client = YfClient::builder()
        .base_quote_api(
            Url::parse(&format!("{}/v10/finance/quoteSummary/", server.base_url())).unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let t = Ticker::new(&client, sym);
    let e = t.earnings(None).await.unwrap();

    mock.assert();
    assert!(
        !e.yearly.is_empty() || !e.quarterly.is_empty() || !e.quarterly_eps.is_empty(),
        "record with YF_RECORD=1 first"
    );
}

/* ---------------- calendar ---------------- */

#[tokio::test]
async fn offline_calendar_uses_recorded_fixture() {
    // Use META for calendarEvents (record first)
    let sym = "META";
    let server = MockServer::start();

    let mock = server.mock(|when, then| {
        when.method(GET)
            .path(format!("/v10/finance/quoteSummary/{sym}"))
            .query_param("modules", "calendarEvents")
            .query_param("crumb", "crumb");
        then.status(200)
            .header("content-type", "application/json")
            .body(fixture("fundamentals_api_calendarEvents", sym));
    });

    let client = YfClient::builder()
        .base_quote_api(
            Url::parse(&format!("{}/v10/finance/quoteSummary/", server.base_url())).unwrap(),
        )
        ._preauth("cookie", "crumb")
        .build()
        .unwrap();

    let t = Ticker::new(&client, sym);
    let cal = t.calendar().await.unwrap();

    mock.assert();
    assert!(
        !cal.earnings_dates.is_empty()
            || cal.ex_dividend_date.is_some()
            || cal.dividend_payment_date.is_some(),
        "record with YF_RECORD=1 first"
    );
}
