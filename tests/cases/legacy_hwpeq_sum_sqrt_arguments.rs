//! 레거시 hwpeq5 OLE 수식(`\CMD 인자 \TAB`)의 `\SUM` 과 `\SQRT` 도 `\TAB` 으로 닫히는
//! 인자를 받는다.
//!
//! 한/글 97 수식 편집기로 만든 OLE 수식은 같은 식을 현행 문법으로도 저장한다. 한 개체의
//! `Contents` 에 방언 `\SQRT  \OVER 1 \TAB T-1 \TAB  \SUM t=1 \TAB T \TAB X \SUP 2 \TAB  \TAB  \TAB`
//! 과 현행 `sqrt { { 1 } over { T-1 } sum from { t=1 } to { T } { X ^{ 2 } } }` 이 함께 있다.
//! 곧 `\SQRT` 는 인자 하나, `\SUM` 은 아래 끝·위 끝·피가산식 세 개를 받는다. 한/글 인쇄본도
//! `t=1` 을 합 기호 아래, `T` 를 위에 두고 근호가 분수와 합 전체를 덮는다.
//!
//! 수정 전에는 `\SUM`·`\SQRT` 를 이름만 넘겨, 합 기호 뒤에 `t=1TX` 가 한 줄로 붙고
//! 근호는 `1` 만 덮었다.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::renderer::equation::ast::EqNode;
use rhwp::renderer::equation::parser::EqParser;
use rhwp::renderer::equation::tokenizer::tokenize;

fn parse(script: &str) -> EqNode {
    EqParser::new(tokenize(script)).parse()
}

fn children(node: &EqNode) -> Vec<&EqNode> {
    match node {
        EqNode::Row(items) => items.iter().collect(),
        EqNode::Group(inner) => vec![inner],
        EqNode::Fraction { numer, denom } => vec![numer, denom],
        EqNode::Sqrt { index, body } => index.iter().map(|b| &**b).chain([&**body]).collect(),
        EqNode::Superscript { base, sup } => vec![base, sup],
        EqNode::Subscript { base, sub } => vec![base, sub],
        EqNode::SubSup { base, sub, sup } => vec![base, sub, sup],
        EqNode::BigOp { sub, sup, .. } => sub.iter().chain(sup.iter()).map(|b| &**b).collect(),
        _ => Vec::new(),
    }
}

fn find<'a>(node: &'a EqNode, pred: &impl Fn(&EqNode) -> bool) -> Option<&'a EqNode> {
    if pred(node) {
        return Some(node);
    }
    children(node)
        .into_iter()
        .find_map(|child| find(child, pred))
}

fn text(node: &EqNode) -> String {
    match node {
        EqNode::Text(s) | EqNode::Number(s) | EqNode::Symbol(s) => s.clone(),
        other => children(other).into_iter().map(text).collect(),
    }
}

fn sum_limits(node: &EqNode) -> Option<(String, String)> {
    match find(node, &|n| matches!(n, EqNode::BigOp { .. }))? {
        EqNode::BigOp {
            sub: Some(sub),
            sup: Some(sup),
            ..
        } => Some((text(sub), text(sup))),
        _ => None,
    }
}

#[test]
fn legacy_sum_takes_lower_upper_limits_and_summand() {
    let ast = parse(r"\OVER 1 \TAB T \TAB  \SUM t=1 \TAB T \TAB X \SUB i,t \TAB  \TAB ");
    assert_eq!(
        sum_limits(&ast),
        Some(("t=1".to_string(), "T".to_string())),
        "the sum's limits go below and above the sign: {ast:?}"
    );
    assert!(
        find(
            &ast,
            &|n| matches!(n, EqNode::Text(s) if s.eq_ignore_ascii_case("SUM"))
        )
        .is_none(),
        "SUM is a command, not text: {ast:?}"
    );
}

#[test]
fn legacy_sqrt_covers_its_whole_argument() {
    let ast =
        parse(r"\SQRT  \OVER 1 \TAB T-1 \TAB  \SUM t=1 \TAB T \TAB X \SUP 2 \TAB  \TAB  \TAB ");
    let root = find(&ast, &|n| matches!(n, EqNode::Sqrt { .. })).expect("a root");
    let EqNode::Sqrt { index: None, body } = root else {
        panic!("a square root without index: {root:?}");
    };
    assert!(
        find(body, &|n| matches!(n, EqNode::Fraction { .. })).is_some(),
        "the fraction is under the root: {ast:?}"
    );
    assert_eq!(
        sum_limits(body),
        Some(("t=1".to_string(), "T".to_string())),
        "the sum is under the root, with its limits: {ast:?}"
    );
}
