//! Markdown preview (CHG-150): real pulldown-cmark parsing into a block AST,
//! rendered block-by-block with egui widgets — never a text-edit mock. The
//! parser core is pure and testable; Mermaid diagram engines are a separate
//! (still pending) slice and never silently substituted.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Strong(String),
    Emphasis(String),
    Code(String),
    Link { text: String, href: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        spans: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    Code {
        language: Option<String>,
        code: String,
    },
    Quote(Vec<Block>),
    List {
        ordered: bool,
        items: Vec<Vec<Block>>,
    },
    Rule,
}

#[derive(Debug)]
enum Frame {
    Quote(Vec<Block>),
    List {
        ordered: bool,
        items: Vec<Vec<Block>>,
        current: Vec<Block>,
    },
    Item(Vec<Block>),
    Heading {
        level: u8,
        spans: Vec<Inline>,
    },
    Para(Vec<Inline>),
}

/// Parse markdown into blocks (CommonMark core + fenced code + strikethrough).
pub fn parse(source: &str) -> Vec<Block> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    let parser = Parser::new_ext(source, options);

    fn sink_blocks<'a>(stack: &'a mut Vec<Frame>, root: &'a mut Vec<Block>) -> &'a mut Vec<Block> {
        for frame in stack.iter_mut().rev() {
            match frame {
                Frame::Quote(blocks) => return blocks,
                Frame::List { current, .. } => return current,
                Frame::Item(blocks) => return blocks,
                Frame::Heading { .. } | Frame::Para(_) => {}
            }
        }
        root
    }

    fn current_inlines<'a>(stack: &'a mut Vec<Frame>) -> Option<&'a mut Vec<Inline>> {
        for frame in stack.iter_mut().rev() {
            match frame {
                Frame::Para(spans) => return Some(spans),
                Frame::Heading { spans, .. } => return Some(spans),
                _ => {}
            }
        }
        None
    }

    fn push_inline(stack: &mut Vec<Frame>, inline: Inline) {
        if let Some(spans) = current_inlines(stack) {
            spans.push(inline);
        }
    }

    let mut root: Vec<Block> = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    // Inline nesting: (kind, captured text); 0 strong, 1 em, 2 code, 3 link.
    let mut inline_stack: Vec<(u8, String)> = Vec::new();
    let mut link_hrefs: Vec<String> = Vec::new();

    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                stack.push(Frame::Heading {
                    level: level as u8,
                    spans: Vec::new(),
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(Frame::Heading { level, spans }) = stack.pop() {
                    let sink = sink_blocks(&mut stack, &mut root);
                    sink.push(Block::Heading { level, spans });
                }
            }
            Event::Start(Tag::Paragraph) => stack.push(Frame::Para(Vec::new())),
            Event::End(TagEnd::Paragraph) => {
                if let Some(Frame::Para(spans)) = stack.pop() {
                    let sink = sink_blocks(&mut stack, &mut root);
                    sink.push(Block::Paragraph(spans));
                }
            }
            Event::Start(Tag::BlockQuote(_)) => stack.push(Frame::Quote(Vec::new())),
            Event::End(TagEnd::BlockQuote(_)) => {
                if let Some(Frame::Quote(blocks)) = stack.pop() {
                    let sink = sink_blocks(&mut stack, &mut root);
                    sink.push(Block::Quote(blocks));
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = match kind {
                    CodeBlockKind::Fenced(info) => {
                        let info = info.trim().to_string();
                        (!info.is_empty()).then_some(info)
                    }
                    CodeBlockKind::Indented => None,
                };
                stack.push(Frame::Para(Vec::new()));
                link_hrefs.push(language.unwrap_or_default());
                inline_stack.push((2, String::new()));
            }
            Event::End(TagEnd::CodeBlock) => {
                let code = match inline_stack.pop() {
                    Some((2, text)) => text,
                    _ => String::new(),
                };
                let language = link_hrefs.pop().unwrap_or_default();
                let _ = stack.pop(); // Para placeholder frame
                let sink = sink_blocks(&mut stack, &mut root);
                sink.push(Block::Code {
                    language: (!language.is_empty()).then_some(language),
                    code,
                });
            }
            Event::Start(Tag::List(start)) => stack.push(Frame::List {
                ordered: start.is_some(),
                items: Vec::new(),
                current: Vec::new(),
            }),
            Event::End(TagEnd::List(_)) => {
                if let Some(Frame::List {
                    ordered,
                    mut items,
                    mut current,
                }) = stack.pop()
                {
                    if !current.is_empty() {
                        items.push(std::mem::take(&mut current));
                    }
                    let sink = sink_blocks(&mut stack, &mut root);
                    sink.push(Block::List { ordered, items });
                }
            }
            Event::Start(Tag::Item) => stack.push(Frame::Item(Vec::new())),
            Event::End(TagEnd::Item) => {
                if let Some(Frame::Item(blocks)) = stack.pop() {
                    match stack.last_mut() {
                        Some(Frame::List { items, current, .. }) => {
                            if !current.is_empty() {
                                items.push(std::mem::take(current));
                            }
                            items.push(blocks);
                        }
                        _ => {
                            let sink = sink_blocks(&mut stack, &mut root);
                            sink.extend(blocks);
                        }
                    }
                }
            }
            Event::Start(Tag::Emphasis) => inline_stack.push((1, String::new())),
            Event::End(TagEnd::Emphasis) => {
                if let Some((1, text)) = inline_stack.pop() {
                    push_inline(&mut stack, Inline::Emphasis(text));
                }
            }
            Event::Start(Tag::Strong) => inline_stack.push((0, String::new())),
            Event::End(TagEnd::Strong) => {
                if let Some((0, text)) = inline_stack.pop() {
                    push_inline(&mut stack, Inline::Strong(text));
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                link_hrefs.push(dest_url.to_string());
                inline_stack.push((3, String::new()));
            }
            Event::End(TagEnd::Link) => {
                let href = link_hrefs.pop().unwrap_or_default();
                if let Some((3, text)) = inline_stack.pop() {
                    push_inline(&mut stack, Inline::Link { text, href });
                }
            }
            Event::Code(code) => {
                if inline_stack.last().map(|(kind, _)| *kind) == Some(2) {
                    if let Some((_, buffer)) = inline_stack.last_mut() {
                        buffer.push_str(&code);
                    }
                } else {
                    push_inline(&mut stack, Inline::Code(code.to_string()));
                }
            }
            Event::Text(text) => {
                if let Some((_, buffer)) = inline_stack.last_mut() {
                    buffer.push_str(&text);
                } else if let Some(spans) = current_inlines(&mut stack) {
                    spans.push(Inline::Text(text.to_string()));
                }
            }
            Event::SoftBreak => {
                if let Some(spans) = current_inlines(&mut stack) {
                    spans.push(Inline::Text(" ".to_string()));
                }
            }
            Event::HardBreak => {
                if let Some(spans) = current_inlines(&mut stack) {
                    spans.push(Inline::Text("\n".to_string()));
                }
            }
            Event::Rule => {
                let sink = sink_blocks(&mut stack, &mut root);
                sink.push(Block::Rule);
            }
            _ => {}
        }
    }
    root
}

/// Render parsed blocks with egui widgets.
pub fn render(ui: &mut eframe::egui::Ui, blocks: &[Block]) {
    use eframe::egui;
    for block in blocks {
        match block {
            Block::Heading { level, spans } => {
                let text = plain(spans);
                match level {
                    1 => {
                        ui.heading(text);
                    }
                    2 => {
                        ui.add(egui::Label::new(egui::RichText::new(text).strong().size(22.0)));
                    }
                    3 => {
                        ui.add(egui::Label::new(egui::RichText::new(text).strong().size(18.0)));
                    }
                    _ => {
                        ui.add(egui::Label::new(egui::RichText::new(text).strong()));
                    }
                };
            }
            Block::Paragraph(spans) => {
                ui.label(rich(spans));
            }
            Block::Code { language, code } => {
                if language.as_deref() == Some("mermaid") {
                    match crate::mermaid_view::parse(code) {
                        Ok(mut diagram) => {
                            crate::mermaid_view::layout(&mut diagram);
                            crate::mermaid_view::draw(ui, &diagram);
                        }
                        Err(reason) => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "mermaid 子集未覆盖此图（{reason}），源码如下："
                                ))
                                .small()
                                .weak(),
                            );
                            ui.add(
                                egui::Label::new(egui::RichText::new(code).monospace()).wrap(),
                            );
                        }
                    }
                    continue;
                }
                if let Some(language) = language {
                    ui.label(egui::RichText::new(language).small().weak());
                }
                ui.add(egui::Label::new(egui::RichText::new(code).monospace()).wrap());
            }
            Block::Quote(blocks) => {
                ui.indent("quote", |ui| {
                    render(ui, blocks);
                });
            }
            Block::List { ordered, items } => {
                for (index, item) in items.iter().enumerate() {
                    let bullet = if *ordered {
                        format!("{}. ", index + 1)
                    } else {
                        "• ".to_string()
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bullet);
                        ui.vertical(|ui| {
                            render(ui, item);
                        });
                    });
                }
            }
            Block::Rule => {
                ui.separator();
            }
        }
    }
}

fn plain(spans: &[Inline]) -> String {
    let mut out = String::new();
    for span in spans {
        match span {
            Inline::Text(text)
            | Inline::Strong(text)
            | Inline::Emphasis(text)
            | Inline::Code(text) => out.push_str(text),
            Inline::Link { text, .. } => out.push_str(text),
        }
    }
    out
}

fn rich(spans: &[Inline]) -> eframe::egui::RichText {
    let mut text = eframe::egui::RichText::new(plain(spans));
    for span in spans {
        match span {
            Inline::Strong(_) => text = text.strong(),
            Inline::Emphasis(_) => text = text.italics(),
            Inline::Code(_) => text = text.monospace(),
            _ => {}
        }
    }
    text
}
