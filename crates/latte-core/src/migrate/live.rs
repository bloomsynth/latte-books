//! Reading the books straight from the desktop app while it runs, instead of from export
//! files. The app answers XML requests over HTTP on the computer it runs on (port 9000
//! unless changed), with the same XML its export files hold, so the answers go to
//! [`super::books::SourceBooks::read`] as the files do. Sending the requests is the
//! caller's: this module only writes them and reads the list of companies.

use jiff::civil::Date;

use super::books::parse_date;
use super::xml::{self, Node};

/// Where the app listens unless it was set otherwise.
pub const DEFAULT_ADDRESS: &str = "http://localhost:9000";

/// A company open in the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Company {
    pub name: String,
    /// The day its books begin.
    pub books_from: Option<Date>,
}

/// The address to send requests to, from what the user typed: `localhost:9000`,
/// `9000` or a whole URL.
pub fn address(typed: &str) -> String {
    let typed = typed.trim().trim_end_matches('/');
    if typed.is_empty() {
        return DEFAULT_ADDRESS.to_owned();
    }
    if typed.chars().all(|c| c.is_ascii_digit()) {
        return format!("http://localhost:{typed}");
    }
    if typed.starts_with("http://") || typed.starts_with("https://") {
        return typed.to_owned();
    }
    format!("http://{typed}")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn export_request(report: &str, variables: &[(&str, String)]) -> String {
    let mut out = String::from(
        "<ENVELOPE><HEADER><TALLYREQUEST>Export Data</TALLYREQUEST></HEADER><BODY><EXPORTDATA><REQUESTDESC>",
    );
    out.push_str(&format!("<REPORTNAME>{}</REPORTNAME>", escape(report)));
    out.push_str("<STATICVARIABLES><SVEXPORTFORMAT>$$SysName:XML</SVEXPORTFORMAT>");
    for (name, value) in variables {
        out.push_str(&format!("<{name}>{}</{name}>", escape(value)));
    }
    out.push_str("</STATICVARIABLES></REQUESTDESC></EXPORTDATA></BODY></ENVELOPE>");
    out
}

/// Asks for the companies open in the app.
pub fn companies_request() -> String {
    "<ENVELOPE><HEADER><VERSION>1</VERSION><TALLYREQUEST>Export</TALLYREQUEST>\
     <TYPE>Collection</TYPE><ID>Latte Companies</ID></HEADER><BODY><DESC>\
     <STATICVARIABLES><SVEXPORTFORMAT>$$SysName:XML</SVEXPORTFORMAT></STATICVARIABLES>\
     <TDL><TDLMESSAGE><COLLECTION NAME=\"Latte Companies\" ISMODIFY=\"No\">\
     <TYPE>Company</TYPE><FETCH>NAME, BOOKSFROM, STARTINGFROM</FETCH>\
     </COLLECTION></TDLMESSAGE></TDL></DESC></BODY></ENVELOPE>"
        .to_owned()
}

/// Asks for every master of a company, as the Masters export file has them.
pub fn masters_request(company: &str) -> String {
    export_request(
        "List of Accounts",
        &[
            ("SVCURRENTCOMPANY", company.to_owned()),
            ("ACCOUNTTYPE", "All Masters".to_owned()),
        ],
    )
}

/// Asks for a company's vouchers from `from` to `to`, as the Day Book export file has
/// them.
pub fn day_book_request(company: &str, from: Date, to: Date) -> String {
    let day = |d: Date| d.strftime("%Y%m%d").to_string();
    export_request(
        "Day Book",
        &[
            ("SVCURRENTCOMPANY", company.to_owned()),
            ("SVFROMDATE", day(from)),
            ("SVTODATE", day(to)),
        ],
    )
}

/// The companies in an answer to [`companies_request`].
pub fn companies(answer: &[u8]) -> Vec<Company> {
    let text = xml::decode(answer);
    let mut out: Vec<Company> = Vec::new();
    xml::read_records(&text, |node: Node| {
        if node.tag != "COMPANY" {
            return;
        }
        let Some(name) = node.name() else {
            return;
        };
        let books_from = node
            .text_of("BOOKSFROM")
            .or_else(|| node.text_of("STARTINGFROM"))
            .and_then(parse_date);
        if !out.iter().any(|c| c.name == name) {
            out.push(Company { name, books_from });
        }
    });
    out
}

/// Whether an answer is the app's own error, such as for a company that isn't open:
/// its text, if so.
pub fn error(answer: &[u8]) -> Option<String> {
    let text = xml::decode(answer);
    let start = text.find("<LINEERROR>")? + "<LINEERROR>".len();
    let end = text[start..].find("</LINEERROR>")? + start;
    Some(text[start..end].trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn addresses_take_a_port_or_a_host() {
        assert_eq!(address(""), "http://localhost:9000");
        assert_eq!(address("9001"), "http://localhost:9001");
        assert_eq!(address("192.168.1.5:9000/"), "http://192.168.1.5:9000");
        assert_eq!(address("http://pc:9000"), "http://pc:9000");
    }

    #[test]
    fn requests_name_the_company_and_the_days() {
        let request = day_book_request("Kaveri & Sons", date(2025, 4, 1), date(2026, 12, 11));
        assert!(request.contains("<REPORTNAME>Day Book</REPORTNAME>"));
        assert!(request.contains("<SVCURRENTCOMPANY>Kaveri &amp; Sons</SVCURRENTCOMPANY>"));
        assert!(request.contains("<SVFROMDATE>20250401</SVFROMDATE>"));
        assert!(request.contains("<SVTODATE>20261211</SVTODATE>"));
        assert!(masters_request("Kaveri").contains("<ACCOUNTTYPE>All Masters</ACCOUNTTYPE>"));
        assert!(companies_request().contains("<TYPE>Company</TYPE>"));
    }

    #[test]
    fn reads_the_companies_and_errors() {
        let answer = "<ENVELOPE><BODY><DATA><COLLECTION>\
            <COMPANY NAME=\"Kaveri Traders\" RESERVEDNAME=\"\"><BOOKSFROM TYPE=\"Date\">20250401</BOOKSFROM></COMPANY>\
            <COMPANY NAME=\"Demo &amp; Co\"><STARTINGFROM>20240401</STARTINGFROM></COMPANY>\
            </COLLECTION></DATA></BODY></ENVELOPE>";
        assert_eq!(
            companies(answer.as_bytes()),
            vec![
                Company {
                    name: "Kaveri Traders".into(),
                    books_from: Some(date(2025, 4, 1)),
                },
                Company {
                    name: "Demo & Co".into(),
                    books_from: Some(date(2024, 4, 1)),
                },
            ]
        );
        let error =
            "<RESPONSE><LINEERROR>Could not set 'SVCurrentCompany' to 'X'</LINEERROR></RESPONSE>";
        assert_eq!(
            super::error(error.as_bytes()).as_deref(),
            Some("Could not set 'SVCurrentCompany' to 'X'")
        );
        assert_eq!(super::error(answer.as_bytes()), None);
    }
}
