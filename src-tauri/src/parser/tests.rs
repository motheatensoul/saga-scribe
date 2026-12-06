use super::ast::Node;
use super::compiler::{Compiler, CompilerConfig, LemmaMapping};
use super::lexer::Lexer;
use super::wordtokenizer::WordTokenizer;
use std::collections::HashMap;

// ============================================================================
// Lexer Tests
// ============================================================================

#[test]
fn test_lexer_plain_text() {
    let mut lexer = Lexer::new("hello world");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Text(t) if t == "hello world"));
}

#[test]
fn test_lexer_line_break_simple() {
    // Note: // consumes following non-whitespace as line number
    let mut lexer = Lexer::new("hello// world");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 3);
    assert!(matches!(&doc.nodes[0], Node::Text(t) if t == "hello"));
    assert!(matches!(&doc.nodes[1], Node::LineBreak(None)));
    assert!(matches!(&doc.nodes[2], Node::Text(t) if t == " world"));
}

#[test]
fn test_lexer_line_break_with_number() {
    let mut lexer = Lexer::new("hello//5 world");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 3);
    assert!(matches!(&doc.nodes[1], Node::LineBreak(Some(n)) if n == "5"));
}

#[test]
fn test_lexer_page_break() {
    let mut lexer = Lexer::new("hello///1r world");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 3);
    assert!(matches!(&doc.nodes[1], Node::PageBreak(n) if n == "1r"));
}

#[test]
fn test_lexer_abbreviation() {
    let mut lexer = Lexer::new("{dr=doctor}");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Expansion { mark, expansion } if mark == "dr" && expansion == "doctor"));
}

#[test]
fn test_lexer_gap_without_quantity() {
    let mut lexer = Lexer::new("[...]");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Gap { quantity: None, supplied: None }));
}

#[test]
fn test_lexer_gap_with_quantity() {
    let mut lexer = Lexer::new("[...3]");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Gap { quantity: Some(3), supplied: None }));
}

#[test]
fn test_lexer_supplied() {
    let mut lexer = Lexer::new("<missing>");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Supplied(t) if t == "missing"));
}

#[test]
fn test_lexer_supplied_block() {
    // With whitespace in it, supplied text is markup around words
    let doc = Lexer::new("<missing text>").parse().unwrap();
    assert!(matches!(&doc.nodes[0], Node::Open(markup) if markup.name == "supplied" && markup.opener == "<"), "{:?}", doc.nodes);
    // `.supplied{…}` is markup like any other element's
    let doc = Lexer::new(".supplied{missing}").parse().unwrap();
    assert!(matches!(&doc.nodes[0], Node::Inline { markup, .. } | Node::Open(markup) if markup.name == "supplied"), "{:?}", doc.nodes);
}

#[test]
fn test_supplied_text_over_several_words() {
    let xml = squash(&compile_plain("ok <tveir menn> kómu kæn<n>a < einn>").unwrap());
    assert_eq!(
        xml,
        "<w>ok</w><supplied><w>tveir</w><w>menn</w></supplied><w>kómu</w><w>kæn<supplied>n</supplied>a</w><supplied><w>einn</w></supplied>"
    );
}

#[test]
fn test_lexer_norm_wrapper() {
    let mut lexer = Lexer::new(".norm{,}");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Norm(t) if t == ","));
}

#[test]
fn test_lexer_deletion() {
    let mut lexer = Lexer::new("-{removed}-");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Deletion(t) if t == "removed"));
}

#[test]
fn test_lexer_addition() {
    let mut lexer = Lexer::new("+{added}+");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Addition(t) if t == "added"));
}

#[test]
fn test_lexer_note() {
    let mut lexer = Lexer::new("^{margin note}");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Note(t) if t == "margin note"));
}

#[test]
fn test_lexer_unclear() {
    let mut lexer = Lexer::new("?{illegible}?");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Unclear(t) if t == "illegible"));
}

#[test]
fn test_lexer_entity() {
    let mut lexer = Lexer::new(":thorn:");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Entity(name) if name == "thorn"));
}

#[test]
fn test_lexer_word_continuation() {
    // Note: ~// consumes following non-whitespace as line number
    let mut lexer = Lexer::new("hel~// lo");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 4);
    assert!(matches!(&doc.nodes[0], Node::Text(t) if t == "hel"));
    assert!(matches!(&doc.nodes[1], Node::WordContinuation));
    assert!(matches!(&doc.nodes[2], Node::LineBreak(None)));
    assert!(matches!(&doc.nodes[3], Node::Text(t) if t == " lo"));
}

#[test]
fn test_lexer_word_boundary() {
    let mut lexer = Lexer::new("word1|word2");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 3);
    assert!(matches!(&doc.nodes[1], Node::WordBoundary));
}

#[test]
fn test_lexer_complex_input() {
    let input = "//1 :eth:is is {a=abbrev} test// with [...] gaps";
    let mut lexer = Lexer::new(input);
    let doc = lexer.parse().unwrap();
    // Should have: LineBreak, Entity, Text, Expansion, Text, LineBreak, Text, Gap, Text
    assert!(doc.nodes.len() >= 5);
}

#[test]
fn test_lexer_utf8_characters() {
    // Test that multi-byte UTF-8 characters don't cause panics
    let mut lexer = Lexer::new("Þörður með öðrum");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Text(t) if t == "Þörður með öðrum"));
}

#[test]
fn test_lexer_utf8_with_constructs() {
    // Test UTF-8 mixed with DSL constructs
    let mut lexer = Lexer::new("hér er {skáld=skáldskapur} og <ævintýri>");
    let doc = lexer.parse().unwrap();
    assert!(doc.nodes.len() >= 4); // Text, Expansion, Text, Supplied
    assert!(matches!(&doc.nodes[0], Node::Text(t) if t == "hér er "));
}

#[test]
fn test_lexer_utf8_in_brackets() {
    // Test UTF-8 inside bracketed content
    let mut lexer = Lexer::new("{þ=þorn}");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Expansion { mark, expansion } if mark == "þ" && expansion == "þorn"));
}

// ============================================================================
// Word Tokenizer Tests
// ============================================================================

#[test]
fn test_word_tokenizer_simple_words() {
    let tokenizer = WordTokenizer::new();
    let nodes = vec![Node::Text("hello world".to_string())];
    let result = tokenizer.tokenize(nodes);

    // Should produce 2 Word nodes
    assert_eq!(result.len(), 2);
    assert!(matches!(&result[0], Node::Word(_)));
    assert!(matches!(&result[1], Node::Word(_)));
}

#[test]
fn test_word_tokenizer_punctuation() {
    let tokenizer = WordTokenizer::new();
    let nodes = vec![Node::Text("hello, world.".to_string())];
    let result = tokenizer.tokenize(nodes);

    // Should produce: Word(hello), Punctuation(,), Word(world), Punctuation(.)
    assert_eq!(result.len(), 4);
    assert!(matches!(&result[0], Node::Word(_)));
    assert!(matches!(&result[1], Node::Punctuation(_)));
    assert!(matches!(&result[2], Node::Word(_)));
    assert!(matches!(&result[3], Node::Punctuation(_)));
}

#[test]
fn test_word_tokenizer_with_line_break() {
    let tokenizer = WordTokenizer::new();
    let nodes = vec![
        Node::Text("hello".to_string()),
        Node::LineBreak(None),
        Node::Text(" world".to_string()),
    ];
    let result = tokenizer.tokenize(nodes);

    // "hello" + LineBreak in one word (heuristic), then "world" in another
    // Result: Word(hello, LineBreak), Word(world)
    assert_eq!(result.len(), 2);
}

#[test]
fn test_word_tokenizer_explicit_continuation() {
    let tokenizer = WordTokenizer::new();
    let nodes = vec![
        Node::Text("hel".to_string()),
        Node::WordContinuation,
        Node::LineBreak(None),
        Node::Text("lo".to_string()),
    ];
    let result = tokenizer.tokenize(nodes);

    // Should produce one word containing all parts
    assert_eq!(result.len(), 1);
    assert!(matches!(&result[0], Node::Word(children) if children.len() >= 2));
}

#[test]
fn test_word_tokenizer_norm_wrapper_boundary() {
    let tokenizer = WordTokenizer::new();
    let nodes = vec![
        Node::Text("word".to_string()),
        Node::Norm(",".to_string()),
        Node::Text("next".to_string()),
    ];
    let result = tokenizer.tokenize(nodes);

    assert_eq!(result.len(), 3);
    assert!(matches!(&result[1], Node::Norm(text) if text == ","));
}

// ============================================================================
// Compiler Tests
// ============================================================================

#[test]
fn test_compiler_plain_text() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("hello world").unwrap();
    assert_eq!(result, "hello world");
}

#[test]
fn test_compiler_line_break() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("hello// world").unwrap();
    assert!(result.contains("<lb/>\n"));
}

#[test]
fn test_compiler_line_break_with_number() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("hello//5 world").unwrap();
    assert!(result.contains("<lb n=\"5\"/>"));
}

#[test]
fn test_compiler_auto_line_numbers() {
    let config = CompilerConfig {
        word_wrap: false,
        auto_line_numbers: true,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile("line1// line2// line3").unwrap();
    assert!(result.contains("<lb n=\"1\"/>"));
    assert!(result.contains("<lb n=\"2\"/>"));
}

#[test]
fn test_compiler_page_break() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("hello///1r world").unwrap();
    assert!(result.contains("<pb n=\"1r\"/>"));
}

#[test]
fn test_compiler_abbreviation() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("{dr=doctor}").unwrap();
    assert!(result.contains("<am>dr</am><ex>doctor</ex>"), "{result}");
    let result = Compiler::new().with_choice_abbreviations(true).compile("{dr=doctor}").unwrap();
    assert!(result.contains("<choice><abbr>dr</abbr><expan>doctor</expan></choice>"), "{result}");
    // An `=` in the mark as text is escaped
    let result = Compiler::new().compile(r"{d\=r=doctor}").unwrap();
    assert!(result.contains("<am>d=r</am><ex>doctor</ex>"), "{result}");
}

#[test]
fn test_compiler_gap() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("[...3]").unwrap();
    assert!(result.contains("<gap reason=\"illegible\" quantity=\"3\" unit=\"chars\"/>"));
}

#[test]
fn test_compiler_supplied() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("<missing>").unwrap();
    assert!(result.contains("<supplied>missing</supplied>"));
}

#[test]
fn test_compiler_norm_wrapper() {
    let config = CompilerConfig {
        word_wrap: false,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile(".norm{,}").unwrap();
    assert!(result.contains("<pc>"));
    assert!(result.contains("<me:norm>,</me:norm>"));
}

#[test]
fn test_compiler_normalized_form_without_lemma() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };
    let mut lemmas = HashMap::new();
    let norm_only = LemmaMapping { lemma: String::new(), msa: String::new(), normalized: Some("maðr".to_string()) };
    lemmas.insert(0, norm_only);
    let mut compiler = Compiler::new().with_config(config).with_lemma_mappings(lemmas);
    let result = compiler.compile("maþr").unwrap();
    assert!(result.contains("<me:norm>maðr</me:norm>"), "{result}");
    assert!(!result.contains("lemma="), "{result}");
}

#[test]
fn test_compiler_deletion() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("-{removed}-").unwrap();
    assert!(result.contains("<del>removed</del>"));
}

#[test]
fn test_compiler_addition() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("+{added}+").unwrap();
    assert!(result.contains("<add>added</add>"));
}

#[test]
fn test_compiler_note() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("^{note}").unwrap();
    assert!(result.contains("<note>note</note>"));
}

#[test]
fn test_compiler_unclear() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("?{unclear}?").unwrap();
    assert!(result.contains("<unclear>unclear</unclear>"));
}

#[test]
fn test_compiler_entity() {
    let mut compiler = Compiler::new();
    let result = compiler.compile(":thorn:").unwrap();
    assert_eq!(result, "&thorn;");
}

#[test]
fn test_compiler_word_wrap() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile("hello world").unwrap();
    assert!(result.contains("<w>hello</w>"));
    assert!(result.contains("<w>world</w>"));
}

#[test]
fn test_compiler_punctuation_wrap() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile("hello, world.").unwrap();
    assert!(result.contains("<w>hello</w>"));
    assert!(result.contains("<pc>,</pc>"));
    assert!(result.contains("<w>world</w>"));
    assert!(result.contains("<pc>.</pc>"));
}

#[test]
fn test_compiler_xml_escaping() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("<a & b>").unwrap();
    // The <a & b> should be parsed as supplied text, so inner & is escaped
    assert!(result.contains("&amp;"));
}

#[test]
fn test_compiler_newlines_in_output() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile("hello world").unwrap();
    // Each <w> should be followed by newline
    assert!(result.contains("</w>\n"));
}

// ============================================================================
// Integration Tests
// ============================================================================

#[test]
fn test_full_pipeline_menota_style() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: true,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);

    let input = "//1 :eth:at is {go:d:=good}// word";
    let result = compiler.compile(input).unwrap();

    // Should have line breaks with numbers
    assert!(result.contains("<lb n=\"1\"/>"));
    assert!(result.contains("<lb n=\"2\"/>"));
    // Should have entity reference
    assert!(result.contains("&eth;"));
    // Should have abbreviation
    assert!(result.contains("<am>go&d;</am><ex>good</ex>"), "{result}");
    // Should have word wrapping
    assert!(result.contains("<w>"));
}

// ============================================================================
// Multi-Level Tests
// ============================================================================

#[test]
fn test_lexer_gap_with_supplied() {
    let mut lexer = Lexer::new("[...<missing>]");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Gap { quantity: None, supplied: Some(s) } if s == "missing"));
}

#[test]
fn test_lexer_gap_with_quantity_and_supplied() {
    let mut lexer = Lexer::new("[...3<abc>]");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 1);
    assert!(matches!(&doc.nodes[0], Node::Gap { quantity: Some(3), supplied: Some(s) } if s == "abc"));
}

#[test]
fn test_compiler_gap_with_supplied() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("[...<text>]").unwrap();
    assert!(result.contains("<gap reason=\"illegible\"/>"));
    assert!(result.contains("<supplied>text</supplied>"));
}

#[test]
fn test_compiler_gap_with_quantity_and_supplied() {
    let mut compiler = Compiler::new();
    let result = compiler.compile("[...5<lost>]").unwrap();
    assert!(result.contains("<gap reason=\"illegible\" quantity=\"5\" unit=\"chars\"/>"));
    assert!(result.contains("<supplied>lost</supplied>"));
}

#[test]
fn test_compiler_multi_level_word() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile("hello").unwrap();

    // Should have nested levels inside <w>
    assert!(result.contains("<w>"));
    assert!(result.contains("<me:facs>"));
    assert!(result.contains("<me:dipl>"));
    assert!(result.contains("<me:norm>"));
    assert!(result.contains("</w>"));
}

#[test]
fn test_compiler_multi_level_punctuation() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile(",").unwrap();

    // Should have nested levels inside <pc>
    assert!(result.contains("<pc>"));
    assert!(result.contains("<me:facs>"));
    assert!(result.contains("<me:dipl>"));
    assert!(result.contains("<me:norm>"));
    assert!(result.contains("</pc>"));
}

#[test]
fn test_compiler_multi_level_abbreviation() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile("{dr=doctor}").unwrap();

    // Facsimile shows the mark, diplomatic its expansion, normalized the word
    assert!(result.contains("<me:facs><am>dr</am></me:facs>"), "{result}");
    assert!(result.contains("<me:dipl><ex>doctor</ex></me:dipl>"), "{result}");
    assert!(result.contains("<me:norm>doctor</me:norm>"), "{result}");
}

#[test]
fn test_compiler_multi_level_entity() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };
    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile(":eth:").unwrap();

    // Facsimile shows entity reference
    assert!(result.contains("<me:facs>&eth;</me:facs>"));
    // Without entities registry, diplomatic and normalized fall back to entity reference
    assert!(result.contains("<me:dipl>&eth;</me:dipl>"));
    assert!(result.contains("<me:norm>&eth;</me:norm>"));
}

// ============================================================================
// Lemma Attribute Tests
// ============================================================================

#[test]
fn test_compiler_lemma_attributes_single_level() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mut mappings = HashMap::new();
    // Now keyed by word INDEX (0 = first word)
    mappings.insert(
        0u32,
        LemmaMapping {
            lemma: "kona".to_string(),
            msa: "xNC cN nP gF".to_string(),
            normalized: None,
        },
    );

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_lemma_mappings(mappings);
    let result = compiler.compile("konur").unwrap();

    assert_eq!(
        result.trim(),
        r#"<w lemma="kona" me:msa="xNC cN nP gF">konur</w>"#
    );
}

#[test]
fn test_lexer_linebreak_number_parsing() {
    // Test if //2Text (no space) is parsed as LineBreak(n="2Text")
    // If so, we need to ensure Importer adds a space.
    let dsl = "//2Text";
    let mut lexer = Lexer::new(dsl);
    let document = lexer.parse().unwrap();
    
    println!("Nodes: {:?}", document.nodes);
    
    // Check the first node
    if let Some(Node::LineBreak(Some(n))) = document.nodes.first() {
        println!("Line number parsed as: '{}'", n);
        assert_ne!(n, "2Text", "Lexer shouldn't eat text into line number!");
        assert_eq!(n, "2", "Lexer should parse number correctly");
    }
}

#[test]
fn test_compiler_lemma_attributes_multi_level() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };
    let mut mappings = HashMap::new();
    // Now keyed by word INDEX (0 = first word)
    mappings.insert(
        0u32,
        LemmaMapping {
            lemma: "vera".to_string(),
            msa: "xVB fF p3 nS tPT mIN vA".to_string(),
            normalized: None,
        },
    );

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_lemma_mappings(mappings);
    let result = compiler.compile("var").unwrap();

    // Should have lemma/msa attributes on <w>
    assert!(result.contains(r#"lemma="vera""#));
    assert!(result.contains(r#"me:msa="xVB fF p3 nS tPT mIN vA""#));
    assert!(result.contains("<me:facs>var</me:facs>"));
}

#[test]
fn test_compiler_lemma_only_for_confirmed_index() {
    // Test that lemma is only applied to the SPECIFIC word index, not all matching wordforms
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mut mappings = HashMap::new();
    // Only confirm word at index 0 (first "kona")
    mappings.insert(
        0u32,
        LemmaMapping {
            lemma: "kona".to_string(),
            msa: "xNC cN nS gF".to_string(),
            normalized: None,
        },
    );

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_lemma_mappings(mappings);
    // Two instances of "kona" - only first should have lemma
    let result = compiler.compile("kona kona").unwrap();

    // First word (index 0) should have lemma
    assert!(result.contains(r#"<w lemma="kona" me:msa="xNC cN nS gF">kona</w>"#));
    // Second word (index 1) should NOT have lemma
    assert!(result.contains("<w>kona</w>"));
}

#[test]
fn test_compiler_lemma_attributes_no_mapping() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mappings = HashMap::new(); // Empty mappings

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_lemma_mappings(mappings);
    let result = compiler.compile("unknown").unwrap();

    // Should NOT have lemma or msa attributes
    assert!(result.contains("<w>unknown</w>"));
    assert!(!result.contains("lemma="));
    assert!(!result.contains("me:msa="));
}

#[test]
fn test_compiler_lemma_attributes_escaping() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };
    let mut mappings = HashMap::new();
    mappings.insert(
        0u32,
        LemmaMapping {
            lemma: "test & <special>".to_string(),
            msa: "xNC".to_string(),
            normalized: None,
        },
    );

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_lemma_mappings(mappings);
    let result = compiler.compile("test").unwrap();

    // Special characters in lemma should be escaped
    assert!(result.contains("&amp;"));
    assert!(result.contains("&lt;"));
}

#[test]
fn test_lexer_compound_join() {
    let mut lexer = Lexer::new("upp~haf");
    let doc = lexer.parse().unwrap();
    assert_eq!(doc.nodes.len(), 3);
    assert!(matches!(&doc.nodes[0], Node::Text(t) if t == "upp"));
    assert!(matches!(&doc.nodes[1], Node::CompoundJoin));
    assert!(matches!(&doc.nodes[2], Node::Text(t) if t == "haf"));
}

#[test]
fn test_compiler_compound_join_single_level() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };

    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile("upp~haf").unwrap();

    // In single level, compound join shows space
    assert!(result.contains("<w>upp haf</w>"));
}

#[test]
fn test_compiler_compound_join_multi_level() {
    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };

    let mut compiler = Compiler::new().with_config(config);
    let result = compiler.compile("upp~haf").unwrap();

    // Facsimile and diplomatic show space, normalized joins
    assert!(result.contains("<me:facs>upp haf</me:facs>"));
    assert!(result.contains("<me:dipl>upp haf</me:dipl>"));
    assert!(result.contains("<me:norm>upphaf</me:norm>"));
}

// ============================================================================
// Annotation Output Tests
// ============================================================================

#[test]
fn test_compiler_annotation_semantic() {
    use crate::annotations::{
        Annotation, AnnotationSet, AnnotationTarget, AnnotationType, AnnotationValue,
    };

    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };

    // Create an annotation set with a semantic annotation for word index 0
    let ann_set = AnnotationSet {
        version: "1.0".to_string(),
        annotations: vec![Annotation {
            id: "sem-1".to_string(),
            annotation_type: AnnotationType::Semantic,
            target: AnnotationTarget::Word { word_index: 0 },
            value: AnnotationValue::Semantic {
                category: "person".to_string(),
                subcategory: Some("masculine-name".to_string()),
                identifier: None,
                label: Some("Gunnarr".to_string()),
            },
            metadata: None,
        }],
    };

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_annotations(&ann_set);
    let result = compiler.compile("Gunnarr").unwrap();

    // Word should have @ana attribute with semantic category
    assert!(result.contains("ana=\"#person:masculine-name\""));
}

#[test]
fn test_compiler_annotation_note() {
    use crate::annotations::{
        Annotation, AnnotationSet, AnnotationTarget, AnnotationType, AnnotationValue,
    };

    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };

    // Create an annotation set with a note annotation
    let ann_set = AnnotationSet {
        version: "1.0".to_string(),
        annotations: vec![Annotation {
            id: "note-1".to_string(),
            annotation_type: AnnotationType::Note,
            target: AnnotationTarget::Word { word_index: 0 },
            value: AnnotationValue::Note {
                text: "Unclear reading".to_string(),
                category: Some("editorial".to_string()),
            },
            metadata: None,
        }],
    };

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_annotations(&ann_set);
    let result = compiler.compile("word").unwrap();

    // Word should contain a note element
    assert!(result.contains("<note type=\"editorial\">Unclear reading</note>"));
}

#[test]
fn test_compiler_annotation_paleographic() {
    use crate::annotations::{
        Annotation, AnnotationSet, AnnotationTarget, AnnotationType, AnnotationValue,
        PaleographicType,
    };

    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };

    // Create an annotation set with a paleographic annotation
    let ann_set = AnnotationSet {
        version: "1.0".to_string(),
        annotations: vec![Annotation {
            id: "paleo-1".to_string(),
            annotation_type: AnnotationType::Paleographic,
            target: AnnotationTarget::Word { word_index: 0 },
            value: AnnotationValue::Paleographic {
                observation_type: PaleographicType::Damage,
                description: Some("Hole in parchment".to_string()),
                certainty: Some(0.3),
            },
            metadata: None,
        }],
    };

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_annotations(&ann_set);
    let result = compiler.compile("text").unwrap();

    // Word should have @ana and @cert attributes
    assert!(result.contains("ana=\"#paleo:damage\""));
    assert!(result.contains("cert=\"low\""));
}

#[test]
fn test_compiler_annotation_multiple_on_word() {
    use crate::annotations::{
        Annotation, AnnotationSet, AnnotationTarget, AnnotationType, AnnotationValue,
    };

    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: false,
        levels: None,
    };

    // Create an annotation set with multiple annotations on the same word
    let ann_set = AnnotationSet {
        version: "1.0".to_string(),
        annotations: vec![
            Annotation {
                id: "sem-1".to_string(),
                annotation_type: AnnotationType::Semantic,
                target: AnnotationTarget::Word { word_index: 0 },
                value: AnnotationValue::Semantic {
                    category: "place".to_string(),
                    subcategory: None,
                    identifier: None,
                    label: None,
                },
                metadata: None,
            },
            Annotation {
                id: "note-1".to_string(),
                annotation_type: AnnotationType::Note,
                target: AnnotationTarget::Word { word_index: 0 },
                value: AnnotationValue::Note {
                    text: "A note".to_string(),
                    category: None,
                },
                metadata: None,
            },
        ],
    };

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_annotations(&ann_set);
    let result = compiler.compile("Nidaros").unwrap();

    // Word should have both @ana attribute and note element
    assert!(result.contains("ana=\"#place\""));
    assert!(result.contains("<note>A note</note>"));
}

#[test]
fn test_compiler_menota_character_annotation() {
    use crate::annotations::{
        Annotation, AnnotationSet, AnnotationTarget, AnnotationType, AnnotationValue,
        MenotaObservationType, MenotaCharType,
    };

    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };

    // Create an annotation set with a character annotation (Initial) on the first letter
    let ann_set = AnnotationSet {
        version: "1.0".to_string(),
        annotations: vec![Annotation {
            id: "char-1".to_string(),
            annotation_type: AnnotationType::Paleographic,
            target: AnnotationTarget::Character { 
                word_index: 0,
                char_start: 0,
                char_end: 0 // Inclusive: just the first character
            },
            value: AnnotationValue::MenotaPaleographic {
                observation_type: MenotaObservationType::Character,
                unclear_reason: None,
                add_place: None,
                add_type: None,
                hand: None,
                del_rend: None,
                supplied_reason: None,
                resp: None,
                source: None,
                char_type: Some(MenotaCharType::Initial),
                char_size: None,
                description: None,
                certainty: None,
            },
            metadata: None,
        }],
    };

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_annotations(&ann_set);
    
    // "Hér" - annotate "H"
    let result = compiler.compile("Hér").unwrap();

    // Should contain <c type="initial">H</c> in me:facs
    // me:facs content should be <c type="initial">H</c>ér
    assert!(result.contains(r#"<me:facs><c type="initial">H</c>ér</me:facs>"#));
}

#[test]
fn test_compiler_menota_character_annotation_multi() {
    // Test multi-character annotation (e.g. rubrication on first two chars)
    use crate::annotations::{
        Annotation, AnnotationSet, AnnotationTarget, AnnotationType, AnnotationValue,
        MenotaObservationType, MenotaCharType,
    };

    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };

    // "Hér", annotate "Hé" [0, 1] (inclusive)
    let ann_set = AnnotationSet {
        version: "1.0".to_string(),
        annotations: vec![Annotation {
            id: "char-multi".to_string(),
            annotation_type: AnnotationType::Paleographic,
            target: AnnotationTarget::Character { 
                word_index: 0,
                char_start: 0,
                char_end: 1
            },
            value: AnnotationValue::MenotaPaleographic {
                observation_type: MenotaObservationType::Character,
                unclear_reason: None, add_place: None, add_type: None, hand: None, 
                del_rend: None, supplied_reason: None, resp: None, source: None, 
                char_type: Some(MenotaCharType::Rubric),
                char_size: None, description: None, certainty: None,
            },
            metadata: None,
        }],
    };

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_annotations(&ann_set);
    
    let result = compiler.compile("Hér").unwrap();
    // Should contain <c type="rubric">Hé</c>
    assert!(result.contains(r#"<c type="rubric">Hé</c>"#));
}

#[test]
fn test_compiler_menota_character_annotation_entity() {
    // Test annotation on an entity (treated as 1 char index)
    // :thorn: is 1 char index
    use crate::annotations::{
        Annotation, AnnotationSet, AnnotationTarget, AnnotationType, AnnotationValue,
        MenotaObservationType, MenotaCharType,
    };

    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };

    let ann_set = AnnotationSet {
        version: "1.0".to_string(),
        annotations: vec![Annotation {
            id: "char-entity".to_string(),
            annotation_type: AnnotationType::Paleographic,
            target: AnnotationTarget::Character { 
                word_index: 0,
                char_start: 0,
                char_end: 0 // First "character" is the entity
            },
            value: AnnotationValue::MenotaPaleographic {
                observation_type: MenotaObservationType::Character,
                char_type: Some(MenotaCharType::Initial),
                unclear_reason: None, add_place: None, add_type: None, hand: None, 
                del_rend: None, supplied_reason: None, resp: None, source: None, 
                char_size: None, description: None, certainty: None,
            },
            metadata: None,
        }],
    };

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_annotations(&ann_set);
    
    let result = compiler.compile(":thorn:").unwrap();
    // Should wrap the entity entity reference
    assert!(result.contains(r#"<c type="initial">&thorn;</c>"#));
}

#[test]
fn test_compiler_menota_character_annotation_out_of_bounds() {
    // Regression test: ensure tags are closed even if annotation range exceeds text length
    use crate::annotations::{
        Annotation, AnnotationSet, AnnotationTarget, AnnotationType, AnnotationValue,
        MenotaObservationType, MenotaCharType,
    };

    let config = CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: true,
        wrap_pages: false,
        levels: None,
    };

    // Annotation range [0, 5] but text is "H" (len 1)
    let ann_set = AnnotationSet {
        version: "1.0".to_string(),
        annotations: vec![Annotation {
            id: "char-1".to_string(),
            annotation_type: AnnotationType::Paleographic,
            target: AnnotationTarget::Character { 
                word_index: 0,
                char_start: 0,
                char_end: 5
            },
            value: AnnotationValue::MenotaPaleographic {
                observation_type: MenotaObservationType::Character,
                unclear_reason: None,
                add_place: None,
                add_type: None,
                hand: None,
                del_rend: None,
                supplied_reason: None,
                resp: None,
                source: None,
                char_type: Some(MenotaCharType::Initial),
                char_size: None,
                description: None,
                certainty: None,
            },
            metadata: None,
        }],
    };

    let mut compiler = Compiler::new()
        .with_config(config)
        .with_annotations(&ann_set);
    
    let result = compiler.compile("H").unwrap();
    // Should contain <c type="initial">H</c> - tag must be closed!
    assert!(result.contains(r#"<c type="initial">H</c>"#));
}

fn word_wrapping_compiler(multi_level: bool, auto_line_numbers: bool) -> Compiler<'static> {
    Compiler::new().with_config(CompilerConfig {
        word_wrap: true,
        auto_line_numbers,
        multi_level,
        wrap_pages: false,
        levels: None,
    })
}

#[test]
fn test_lexer_word_continuation_number_is_digits_only() {
    // The importer writes in-word breaks without a space: "to~//5þings"
    let doc = Lexer::new("hel~//5lo").parse().unwrap();
    assert_eq!(doc.nodes.len(), 4);
    assert!(matches!(&doc.nodes[2], Node::LineBreak(Some(n)) if n == "5"));
    assert!(matches!(&doc.nodes[3], Node::Text(t) if t == "lo"));
}

#[test]
fn test_compile_word_continuation_single_level() {
    for dsl in ["one hel~//5lo two", "one hel~//5 lo two"] {
        let xml = word_wrapping_compiler(false, false).compile(dsl).unwrap();
        assert!(xml.contains("<w>hel<lb n=\"5\"/>lo</w>"), "{dsl}: {xml}");
        assert_eq!(xml.matches("<w>").count(), 3, "{dsl}: {xml}");
    }
}

#[test]
fn test_compile_word_continuation_multi_level() {
    let xml = word_wrapping_compiler(true, false)
        .compile("one hel~//5lo two")
        .unwrap();
    // MENOTA: the break sits inside facs/dipl, and after the normalized form
    assert!(xml.contains("<me:facs>hel<lb n=\"5\"/>lo</me:facs>"), "{xml}");
    assert!(xml.contains("<me:dipl>hel<lb n=\"5\"/>lo</me:dipl>"), "{xml}");
    assert!(xml.contains("<me:norm>hello<lb n=\"5\"/></me:norm>"), "{xml}");
    assert_eq!(xml.matches("<w>").count(), 3, "{xml}");
}

#[test]
fn test_compile_word_continuation_auto_numbers() {
    let xml = word_wrapping_compiler(false, true)
        .compile("// one hel~//lo // two")
        .unwrap();
    assert!(xml.contains("<w>hel<lb n=\"2\"/>lo</w>"), "{xml}");
    assert!(xml.contains("<lb n=\"3\"/>"), "{xml}");
}

#[test]
fn test_lexer_paragraph_break_only_standalone() {
    let doc = Lexer::new(".p a .p\nb word.p .prolog .p.").parse().unwrap();
    let breaks = doc.nodes.iter().filter(|n| matches!(n, Node::ParagraphBreak)).count();
    assert_eq!(breaks, 2, "{:?}", doc.nodes);
    let text: String = doc
        .nodes
        .iter()
        .filter_map(|n| match n {
            Node::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert!(text.contains("word.p .prolog .p."), "{text}");
}

#[test]
fn test_compile_paragraphs_without_page_wrapping() {
    let xml = word_wrapping_compiler(false, false).compile(".p a b .p c").unwrap();
    assert_eq!(xml.matches("<p>").count(), 2, "{xml}");
    assert_eq!(xml.matches("</p>").count(), 2, "{xml}");
    assert!(xml.trim_end().ends_with("</p>"), "{xml}");
    let first = xml.find("<w>c</w>").unwrap();
    assert!(xml[..first].contains("</p>\n<p>"), "c starts the second paragraph: {xml}");
}

#[test]
fn test_compile_paragraphs_with_page_wrapping() {
    let mut compiler = Compiler::new().with_config(CompilerConfig {
        word_wrap: true,
        auto_line_numbers: false,
        multi_level: false,
        wrap_pages: true,
        levels: None,
    });
    // `.p` right after a page break uses the paragraph the page opened
    let xml = compiler.compile("///1r .p a .p b ///1v c").unwrap();
    assert_eq!(xml.matches("<p>").count(), 3, "{xml}");
    assert_eq!(xml.matches("</p>").count(), 3, "{xml}");
    assert!(!xml.contains("<p>\n</p>"), "no empty paragraph: {xml}");
}

#[test]
fn test_lone_punctuation_entity_is_punctuation() {
    let mut compiler = word_wrapping_compiler(false, false);
    let xml = compiler.compile("þa :middot: þo :middot:Q:middot: þa:middot:").unwrap();
    assert!(xml.contains("<pc>&middot;</pc>"), "{xml}");
    // Glued to letters, it is part of the word
    assert!(xml.contains("<w>&middot;Q&middot;</w>"), "{xml}");
    assert!(xml.contains("<w>þa&middot;</w>"), "{xml}");
    // A lone entity that is a letter or abbreviation sign is still a word
    let xml = compiler.compile(":etslash: :inodot:").unwrap();
    assert_eq!(xml.matches("<w>").count(), 2, "{xml}");
    assert!(!xml.contains("<pc>"), "{xml}");
}

#[test]
fn test_tokens_know_their_source_ranges() {
    let dsl = "//4 maþr {k:bar:=konungr}, hel~//5 lo :middot: .p upp~haf";
    let nodes = Lexer::new(dsl).parse_spanned().unwrap();
    let tokens = WordTokenizer::new().tokenize_spanned(nodes);
    let texts: Vec<&str> = tokens.iter().map(|(_, span)| &dsl[span.clone()]).collect();
    assert_eq!(
        texts,
        ["//4", "maþr", "{k:bar:=konungr}", ",", "hel~//5 lo", ":middot:", ".p", "upp~haf"]
    );
    // Same tokens as the plain pipeline
    let plain = WordTokenizer::new().tokenize(Lexer::new(dsl).parse().unwrap().nodes);
    assert_eq!(tokens.into_iter().map(|(n, _)| n).collect::<Vec<_>>(), plain);
}

// ============================================================================
// Escaped characters and numerals
// ============================================================================

fn token_texts(dsl: &str) -> Vec<String> {
    let nodes = Lexer::new(dsl).parse().unwrap().nodes;
    WordTokenizer::new().tokenize(nodes).iter().map(crate::identity::node_to_dsl).collect()
}

#[test]
fn test_escaped_characters_are_part_of_the_token() {
    // Punctuation inside a word, and editorial brackets around one
    assert_eq!(token_texts(r"ꝼæ\;ðꝛ iðran\; \(anno\) \[l\]ange"), [r"ꝼæ\;ðꝛ", r"iðran\;", r"\(anno\)", r"\[l\]ange"]);
    // Right after punctuation, an escaped character continues it: one <pc>
    assert_eq!(token_texts(r"a ,\, b .\,"), ["a", r",\,", "b", r".\,"]);
    // `|` keeps them apart
    assert_eq!(token_texts(r",|\(x\)"), [",", r"\(x\)"]);
    // Syntax characters as text
    assert_eq!(token_texts(r"\#1 a\\b \.p \//"), [r"\#1", r"a\\b", r"\.p", r"\//"]);
}

#[test]
fn test_escaped_characters_compile_as_text() {
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: false, wrap_pages: false, levels: None };
    let mut compiler = Compiler::new().with_config(config);
    let xml = compiler.compile(r"ꝼæ\;ðꝛ \(anno\) ,\, a\\b \#").unwrap();
    assert!(xml.contains("<w>ꝼæ;ðꝛ</w>"), "{xml}");
    assert!(xml.contains("<w>(anno)</w>"), "{xml}");
    assert!(xml.contains("<pc>,,</pc>"), "{xml}");
    assert!(xml.contains(r"<w>a\b</w>"), "{xml}");
    // A token of escaped symbols alone is punctuation
    assert!(xml.contains("<pc>#</pc>"), "{xml}");
    // Inside constructs too, where an escaped bracket doesn't close
    let xml = compiler.compile(r"-{a\}b}- ^{x \} y} <a\>b> ?{\}?}?").unwrap();
    for expected in ["<del>a}b</del>", "<note>x } y</note>", "<supplied>a&gt;b</supplied>", "<unclear>}?</unclear>"] {
        assert!(xml.contains(expected), "{expected} in {xml}");
    }
}

#[test]
fn test_numerals_are_tokens_of_their_own() {
    assert_eq!(token_texts("a #.x.# b #.v:iacute:.#,"), ["a", "#.x.#", "b", "#.v:iacute:.#", ","]);
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: true, wrap_pages: false, levels: None };
    let mut compiler = Compiler::new().with_config(config);
    let xml = compiler.compile("ok #.x.# ok").unwrap();
    assert!(xml.contains("<num>\n  <choice>\n    <me:facs>.x.</me:facs>\n    <me:dipl>.x.</me:dipl>"), "{xml}");
    // Not a word: only the two words are numbered
    assert_eq!(compiler.word_keys().len(), 2);
    let mut compiler = Compiler::new();
    assert!(compiler.compile(r"#x\#y#").unwrap().contains("<num>x#y</num>"));
}

#[test]
fn test_unclosed_numeral_is_an_error() {
    let error = Lexer::new("a #.x. b").parse().unwrap_err();
    assert!(error.contains("Expected '#'"), "{error}");
}

#[test]
fn test_break_numbers_in_braces() {
    assert_eq!(token_texts("a //{56r} b ///{fol. 1r} c~//{-3}d"), ["a", "//{56r}", "b", "///{fol. 1r}", "c~//{-3}d"]);
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: false, wrap_pages: false, levels: None };
    let xml = Compiler::new().with_config(config).compile(r"a //{56r} ///{fol. 1r} //{a\}b}").unwrap();
    for expected in [r#"<lb n="56r"/>"#, r#"<pb n="fol. 1r"/>"#, r#"<lb n="a}b"/>"#] {
        assert!(xml.contains(expected), "{expected} in {xml}");
    }
    // Plain where that reads back the same
    use super::syntax::break_number_dsl;
    assert_eq!(break_number_dsl("12", false), "12");
    assert_eq!(break_number_dsl("12v", false), "{12v}");
    assert_eq!(break_number_dsl("12v", true), "12v");
    assert_eq!(break_number_dsl("fol. 1r", true), "{fol. 1r}");
    assert_eq!(break_number_dsl("", false), "{}");
}

#[test]
fn test_supplied_text_is_shorthand() {
    // One word: supplied text with a line break and an entity inside it
    assert_eq!(token_texts("sa<m~//14:thorn:>yct ok"), ["sa<m~//14:thorn:>yct", "ok"]);
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: true, wrap_pages: false, levels: None };
    let mut compiler = Compiler::new().with_config(config);
    let xml = compiler.compile("sa<m~//14þ>yct [...2<a:et:>]").unwrap();
    assert!(xml.contains(r#"<me:facs>sa<lb n="14"/>yct</me:facs>"#), "{xml}");
    assert!(xml.contains(r#"<me:dipl>sa<supplied>m<lb n="14"/>þ</supplied>yct</me:dipl>"#), "{xml}");
    assert!(!xml.contains(":et:"), "{xml}");
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: false, wrap_pages: false, levels: None };
    let xml = Compiler::new().with_config(config).compile("sa<m~//14þ>yct").unwrap();
    assert!(xml.contains(r#"<w>sa<supplied>m<lb n="14"/>þ</supplied>yct</w>"#), "{xml}");
}

#[test]
fn test_deletions_additions_and_unclear_readings_are_shorthand() {
    // One word each, markup inside
    assert_eq!(token_texts("k-{ny[...]}-t a?{þ:er:}?b ok"), ["k-{ny[...]}-t", "a?{þ:er:}?b", "ok"]);
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: false, wrap_pages: false, levels: None };
    let mut compiler = Compiler::new().with_config(config);
    let xml = compiler.compile(r"-{ny[...]}- +{a:thorn:b}+ {?{þ:er:}?=þer} -{a~//2b}- ?{a\:b}?").unwrap();
    for expected in [
        r#"<del>ny<gap reason="illegible"/></del>"#,
        "<add>a&thorn;b</add>",
        "<am><unclear>þ&er;</unclear></am><ex>þer</ex>",
        r#"<del>a<lb n="2"/>b</del>"#,
        "<unclear>a:b</unclear>",
    ] {
        assert!(xml.contains(expected), "{expected} in {xml}");
    }
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: true, wrap_pages: false, levels: None };
    let xml = Compiler::new().with_config(config).compile("-{ny[...]}-t").unwrap();
    assert!(xml.contains(r#"<me:facs><del>ny<gap reason="illegible"/></del>t</me:facs>"#), "{xml}");
    assert!(xml.contains("<me:dipl><del>ny</del>t</me:dipl>"), "{xml}");
}

#[test]
fn test_expansion_is_am_on_facs_and_ex_on_dipl() {
    let config = CompilerConfig { word_wrap: true, multi_level: true, ..Default::default() };
    let mut compiler = Compiler::new().with_config(config);
    let xml = compiler.compile("{:kbar:=konun}gs k{:bar:=onun}gs").unwrap();
    // A letter with the mark fused into it: its base letter stays outside the expansion
    assert!(xml.contains("<me:facs><am>&kbar;</am>gs</me:facs>"), "{xml}");
    assert!(xml.contains("<me:dipl>k<ex>onun</ex>gs</me:dipl>"), "{xml}");
    assert!(xml.contains("<me:norm>konungs</me:norm>"), "{xml}");
    // A mark of its own after the letter
    assert!(xml.contains("<me:facs>k<am>&bar;</am>gs</me:facs>"), "{xml}");
    assert_eq!(xml.matches("<me:dipl>k<ex>onun</ex>gs</me:dipl>").count(), 2, "{xml}");

    // One level: mark and expansion side by side; an expansion without a mark
    let config = CompilerConfig { word_wrap: true, ..Default::default() };
    let mut compiler = Compiler::new().with_config(config);
    let xml = compiler.compile("{:kbar:=konun}gs hæn{=n}aR").unwrap();
    assert!(xml.contains("<w><am>&kbar;</am><ex>konun</ex>gs</w>"), "{xml}");
    assert!(xml.contains("<w>hæn<ex>n</ex>aR</w>"), "{xml}");
    // One word each
    assert_eq!(xml.matches("<w>").count(), 2, "{xml}");
}

#[test]
fn test_expansion_as_choice_where_the_file_uses_it() {
    let config = CompilerConfig { word_wrap: true, ..Default::default() };
    let mut compiler = Compiler::new().with_config(config).with_choice_abbreviations(true);
    let xml = compiler.compile("{kgs=konungs}").unwrap();
    assert!(xml.contains("<w><choice><abbr>kgs</abbr><expan>konungs</expan></choice></w>"), "{xml}");
}

#[test]
fn test_punctuation_in_me_punct_where_the_file_uses_it() {
    let config = CompilerConfig { word_wrap: true, multi_level: true, ..Default::default() };
    let mut compiler = Compiler::new().with_config(config).with_menota_punctuation(true);
    let xml = compiler.compile("ok .").unwrap();
    assert!(xml.contains("<me:punct>\n  <choice>") && xml.contains("</choice>\n</me:punct>"), "{xml}");
    assert!(!xml.contains("<pc>"), "{xml}");
}

// ============================================================================
// Markup: `.name{…}`, `*{…}*`, `&{…}`, `${…}`, pairs, breaks
// ============================================================================

fn compile_plain(dsl: &str) -> Result<String, String> {
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: false, wrap_pages: false, levels: None };
    Compiler::new().with_config(config).compile(dsl)
}

fn compile_menota(dsl: &str) -> String {
    let config = CompilerConfig { word_wrap: true, auto_line_numbers: false, multi_level: true, wrap_pages: false, levels: None };
    Compiler::new().with_config(config).compile(dsl).unwrap()
}

fn squash(xml: &str) -> String {
    xml.lines().map(str::trim).collect()
}

#[test]
fn test_markup_around_words_keeps_them_words() {
    let xml = squash(&compile_plain(".q{Ok sagði} hann &{a b} .psname{Ari}").unwrap());
    assert_eq!(
        xml,
        "<q><w>Ok</w><w>sagði</w></q><w>hann</w><seg><w>a</w><w>b</w></seg><persName><w>Ari</w></persName>"
    );
}

#[test]
fn test_markup_glued_to_a_word_is_inside_it() {
    let xml = squash(&compile_plain("*{A}*nnat .c{S}tephanus h${a}nn").unwrap());
    assert_eq!(xml, "<w><hi>A</hi>nnat</w><w><c>S</c>tephanus</w><w>h<surplus>a</surplus>nn</w>");
}

#[test]
fn test_markup_inside_a_word_is_on_facs_and_dipl() {
    let xml = squash(&compile_menota("*{A}*nnat"));
    assert!(
        xml.contains("<me:facs><hi>A</hi>nnat</me:facs><me:dipl><hi>A</hi>nnat</me:dipl><me:norm>Annat</me:norm>"),
        "{xml}"
    );
}

#[test]
fn test_markup_around_words_in_menota() {
    let xml = squash(&compile_menota(".q{a b}"));
    assert!(xml.starts_with("<q><w>"), "{xml}");
    assert!(xml.ends_with("</w></q>"), "{xml}");
    assert_eq!(xml.matches("<w>").count(), 2);
}

#[test]
fn test_pairs_in_a_choice() {
    let xml = squash(&compile_plain("nu.corr{ſagt=sagt} .trans{a b=b a}").unwrap());
    assert_eq!(
        xml,
        "<w>nu<choice><sic>ſagt</sic><corr>sagt</corr></choice></w><choice><orig><w>a</w><w>b</w></orig><reg><w>b</w><w>a</w></reg></choice>"
    );
    // Without spaces, a pair is inside its word
    assert_eq!(squash(&compile_plain(".corr{a=b} c").unwrap()), "<w><choice><sic>a</sic><corr>b</corr></choice></w><w>c</w>");
    assert!(compile_plain(".corr{sagt}").is_err());
}

#[test]
fn test_reading_space_hand_and_column() {
    let xml = squash(&compile_plain(".rdg[AM70]{Upphaf sogu} .space[3] .hs{hand2} a ///c=B b").unwrap());
    assert_eq!(
        xml,
        "<rdg wit=\"AM70\"><w>Upphaf</w><w>sogu</w></rdg><w><space quantity=\"3\"/></w><handShift new=\"hand2\"/><w>a</w><cb n=\"B\"/><w>b</w>"
    );
}

#[test]
fn test_a_column_break_inside_a_word() {
    let xml = squash(&compile_plain("hel~///c=B lo").unwrap());
    assert_eq!(xml, "<w>hel<cb n=\"B\"/>lo</w>");
}

#[test]
fn test_markup_nests_and_round_trips_as_tokens() {
    let dsl = ".s{.name{.fname{Ari} fróði} sagði}";
    let xml = squash(&compile_plain(dsl).unwrap());
    assert_eq!(
        xml,
        "<s><name><forename><w>Ari</w></forename><w>fróði</w></name><w>sagði</w></s>"
    );
    let (tokens, _) = crate::identity::spanned_dsl_tokens(dsl).unwrap();
    assert_eq!(tokens, [".s{", ".name{", ".fname{", "Ari", "}", "fróði", "}", "sagði", "}"]);
}

#[test]
fn test_markup_mistakes_are_errors() {
    assert!(compile_plain(".q{a .p b}").is_err());
    // Only a reading takes brackets: otherwise they are text
    assert_eq!(squash(&compile_plain(".q[x]").unwrap()), "<pc>.</pc><w>q</w><pc>[</pc><w>x</w><pc>]</pc>");
    assert!(compile_plain("*{a}").is_err());
    assert!(compile_plain(".q{a").is_err());
}

#[test]
fn test_text_that_only_looks_like_markup() {
    // Roman numerals and punctuation stay what they were
    let xml = squash(&compile_plain(".i. a.b c{=e}").unwrap());
    assert!(!xml.contains("<i>"), "{xml}");
}

#[test]
fn test_a_page_number_that_reads_as_a_column_break_is_braced() {
    assert_eq!(super::syntax::break_number_dsl("c=2", true), "{c=2}");
    let xml = squash(&compile_plain("///{c=2} a").unwrap());
    assert!(xml.starts_with("<pb n=\"c=2\"/>"), "{xml}");
}

#[test]
fn test_supplied_text_with_an_escaped_space_is_inside_a_word() {
    let xml = squash(&compile_plain("<hætt\\ til>").unwrap());
    assert_eq!(xml, "<w><supplied>hætt til</supplied></w>");
}
