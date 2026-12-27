use super::*;

#[test]
fn placeholders_dispatch_to_each_engine() {
    let typst = "Hi ⟦Name⟧, $⟦x⟧$ and `⟦raw⟧` and #{ let a = 1 } and ⟦Service period⟧.";
    let got = placeholders(Lang::Typst, typst);
    assert_eq!(got.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Name", "Service period"]);
    for p in &got {
        assert_eq!(&typst[p.range.clone()], format!("⟦{}⟧", p.name));
    }

    let latex = r"Hi ⟦Name⟧, $⟦x⟧$, \verb|⟦raw⟧|, \begin{equation}⟦y⟧\end{equation} and ⟦Service period⟧.";
    let got = placeholders(Lang::Latex, latex);
    assert_eq!(got.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Name", "Service period"]);
    for p in &got {
        assert_eq!(&latex[p.range.clone()], format!("⟦{}⟧", p.name));
    }
}
