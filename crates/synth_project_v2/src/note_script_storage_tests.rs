//! Allocation witnesses without adding a dependency to the language crate.
use super::*;
use synth_script::{
    PortableLexStorageQuote, PortableScriptStorageError,
    lexer::{Token, TokenKind, lex_bounded_note},
};
fn retained(tokens: &Vec<Token>, diags: &Vec<Diagnostic>) -> u64 {
    let mut bytes =
        tokens.capacity() * size_of::<Token>() + diags.capacity() * size_of::<Diagnostic>();
    for token in tokens {
        if let TokenKind::Ident(s) | TokenKind::Str(s) = &token.kind {
            bytes += s.capacity();
        }
    }
    for diag in diags {
        bytes += diag.message.capacity();
    }
    u64::try_from(bytes).unwrap()
}
#[test]
fn real_portable_lexer_output_and_text_backings_fit_the_allocation_free_quote() {
    for source in [
        "".to_owned(),
        "out.vel = note_vel * 0.5".to_owned(),
        "@".repeat(4096),
        "x".repeat(4096),
        format!("\"{}", "é".repeat(2047)),
        "# comment\n out.vel = 1e-3".to_owned(),
    ] {
        let mut quote = None;
        let q = allocation_counter::measure(|| {
            quote = Some(PortableLexStorageQuote::for_source(&source).unwrap());
        });
        assert_eq!(q.count_total, 0);
        let mut output = None;
        let info = allocation_counter::measure(|| {
            output = Some(lex_bounded_note(&source).unwrap());
        });
        let (tokens, diags) = output.unwrap();
        assert_eq!(info.bytes_total, retained(&tokens, &diags));
        assert_eq!(u64::try_from(info.bytes_current).unwrap(), info.bytes_total);
        assert!(info.bytes_total <= quote.unwrap().backing_bytes().as_u64());
    }
    let too_long = " ".repeat(4097);
    let measured = allocation_counter::measure(|| {
        assert!(matches!(
            lex_bounded_note(&too_long),
            Err(PortableScriptStorageError::SourceLength { .. })
        ));
    });
    assert_eq!(measured.count_total, 0);
}
#[test]
fn canonical_script_compilation_preserves_typed_resource_refusal_without_a_partial_program() {
    let graph = GraphId::try_from(1).unwrap();
    let result = PreparedScript::compile_with(graph, "out.vel = 1", [None; 4], |_| {
        Err(PortableScriptStorageError::Allocation(
            "injected portable lexer",
        ))
    });
    assert!(matches!(
        result,
        Err(NoteScriptError::Storage(
            PortableScriptStorageError::Allocation("injected portable lexer")
        ))
    ));
}
