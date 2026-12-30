//! What the words and signs of each kind of file mean.

use std::path::Path;

/// How the rest of a file is read besides its comments, texts and words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Words are names, and a bracket after one means that it is called.
    Code,
    /// Each line starts with a key.
    Keys,
    Markup,
    Markdown,
    /// Lines starting with plus and minus signs.
    Changes,
}

/// A text in quotes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub mark: &'static str,
    pub spans_lines: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    /// The ends of file names, or whole names.
    files: &'static [&'static str],
    /// Programs in the first line of scripts.
    programs: &'static [&'static str],
    pub form: Form,
    pub line_comments: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
    /// The longer marks come first.
    pub quotes: &'static [Quote],
    /// Separated by spaces.
    pub keywords: &'static str,
    /// Whether small and capital letters are the same in keywords.
    pub ignores_case: bool,
}

const fn quote(mark: &'static str) -> Quote {
    Quote {
        mark,
        spans_lines: false,
    }
}

const fn long_quote(mark: &'static str) -> Quote {
    Quote {
        mark,
        spans_lines: true,
    }
}

const DOUBLE: &[Quote] = &[quote("\"")];
const BOTH: &[Quote] = &[quote("\""), quote("'")];
const SLASHES: &[&str] = &["//"];
const HASH: &[&str] = &["#"];
const STARS: Option<(&str, &str)> = Some(("/*", "*/"));

const PLAIN: Language = Language {
    files: &[],
    programs: &[],
    form: Form::Code,
    line_comments: &[],
    block_comment: None,
    quotes: BOTH,
    keywords: "",
    ignores_case: false,
};

static LANGUAGES: &[Language] = &[
    Language {
        files: &[".rs"],
        line_comments: SLASHES,
        block_comment: STARS,
        quotes: &[long_quote("\"")],
        keywords: "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match \
                   mod move mut pub ref return self Self static struct super trait true type unsafe use where while",
        ..PLAIN
    },
    Language {
        files: &[
            ".c", ".h", ".cc", ".cpp", ".cxx", ".hh", ".hpp", ".ino", ".glsl", ".frag", ".vert",
        ],
        line_comments: SLASHES,
        block_comment: STARS,
        keywords: "alignas auto bool break case catch char class const constexpr continue default delete do double else \
                   enum explicit extern false float for friend goto if inline int long mutable namespace new noexcept \
                   nullptr NULL operator override private protected public register return short signed sizeof static \
                   static_cast struct switch template this throw true try typedef typename union unsigned using virtual \
                   void volatile while #include #define #undef #if #ifdef #ifndef #else #elif #endif #pragma #error",
        ..PLAIN
    },
    Language {
        files: &[".java", ".kt", ".kts", ".scala", ".groovy", ".gradle"],
        line_comments: SLASHES,
        block_comment: STARS,
        quotes: &[long_quote("\"\"\""), quote("\""), quote("'")],
        keywords: "abstract as assert boolean break byte case catch char class companion continue data default def do \
                   double else enum extends false final finally float for fun if implements import in instanceof int \
                   interface internal is lateinit long native new null object open override package private protected \
                   public record return sealed short static super suspend switch synchronized this throw throws trait \
                   transient true try val var void volatile when while yield",
        ..PLAIN
    },
    Language {
        files: &[".cs"],
        line_comments: SLASHES,
        block_comment: STARS,
        keywords: "abstract as async await base bool break byte case catch char class const continue decimal default \
                   delegate do double else enum event explicit false finally float for foreach get if in int interface \
                   internal is lock long namespace new null object operator out override params private protected public \
                   readonly record ref return sealed set short static string struct switch this throw true try typeof \
                   uint using var virtual void while yield",
        ..PLAIN
    },
    Language {
        files: &[".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".qml"],
        programs: &["node", "deno", "bun", "gjs"],
        line_comments: SLASHES,
        block_comment: STARS,
        quotes: &[long_quote("`"), quote("\""), quote("'")],
        keywords: "abstract any as async await boolean break case catch class const constructor continue debugger declare \
                   default delete do else enum export extends false finally for from function get if implements import in \
                   instanceof interface keyof let namespace never new null number of private protected public readonly \
                   return set static string super switch this throw true try type typeof undefined unknown var void \
                   while yield",
        ..PLAIN
    },
    Language {
        files: &[".go"],
        line_comments: SLASHES,
        block_comment: STARS,
        quotes: &[long_quote("`"), quote("\""), quote("'")],
        keywords: "any bool break byte case chan const continue default defer else error fallthrough false float32 float64 \
                   for func go goto if import int int32 int64 interface iota make map new nil package range return rune \
                   select string struct switch true type uint uint8 uint32 uint64 var",
        ..PLAIN
    },
    Language {
        files: &[".swift", ".dart", ".zig", ".vala"],
        line_comments: SLASHES,
        block_comment: STARS,
        quotes: &[long_quote("\"\"\""), quote("\""), quote("'")],
        keywords: "abstract as async await break case catch class const continue default defer do else enum extension \
                   false final fn for func guard if import in init int interface internal is late let namespace new nil \
                   null override private protocol pub public required return self signal static struct super switch this \
                   throw throws true try union using var void while with yield",
        ..PLAIN
    },
    Language {
        files: &[".py", ".pyi", ".pyw", "SConstruct", "meson.build"],
        programs: &["python"],
        line_comments: HASH,
        quotes: &[long_quote("\"\"\""), long_quote("'''"), quote("\""), quote("'")],
        keywords: "and as assert async await break case class continue def del elif else except False finally for from \
                   global if import in is lambda match None nonlocal not or pass raise return self True try while with \
                   yield",
        ..PLAIN
    },
    Language {
        files: &[
            ".sh",
            ".bash",
            ".zsh",
            ".fish",
            ".bashrc",
            ".zshrc",
            ".profile",
            ".bash_profile",
            "PKGBUILD",
            ".install",
        ],
        programs: &["sh", "bash", "zsh", "fish", "dash"],
        line_comments: HASH,
        quotes: &[long_quote("\""), long_quote("'")],
        keywords: "alias break case continue declare do done echo elif else end esac eval exec exit export fi for function \
                   if in local read readonly return set shift source then trap unset until while",
        ..PLAIN
    },
    Language {
        files: &[
            ".rb", "Gemfile", "Rakefile", ".pl", ".pm", ".r", ".R", ".jl", ".ex", ".exs",
        ],
        programs: &["ruby", "perl", "Rscript", "julia", "elixir"],
        line_comments: HASH,
        keywords: "alias and begin break case class def defmodule defp do else elsif end ensure export false FALSE for \
                   foreach function if import in library module my new next nil not NULL or our package print private \
                   redo require rescue return self sub super then true TRUE undef unless until use using when while \
                   yield",
        ..PLAIN
    },
    Language {
        files: &[".php"],
        programs: &["php"],
        line_comments: &["//", "#"],
        block_comment: STARS,
        keywords: "abstract and array as break case catch class clone const continue declare default do echo else elseif \
                   empty enum extends false final finally fn for foreach function global if implements include instanceof \
                   interface isset match namespace new null or print private protected public readonly require \
                   require_once return static switch throw trait true try unset use var while yield",
        ..PLAIN
    },
    Language {
        files: &[".lua"],
        programs: &["lua"],
        line_comments: &["--"],
        block_comment: Some(("--[[", "]]")),
        keywords: "and break do else elseif end false for function goto if in local nil not or repeat return then true \
                   until while",
        ..PLAIN
    },
    Language {
        files: &[".sql"],
        line_comments: &["--"],
        block_comment: STARS,
        keywords: "add all alter and as asc begin between by case check column commit constraint count create cross default \
                   delete desc distinct drop else end exists foreign from full group having if in index inner insert into \
                   is join key left like limit not null offset on or order outer primary references returning right \
                   rollback select set table then transaction trigger union unique update values view when where with",
        ignores_case: true,
        ..PLAIN
    },
    Language {
        files: &[".hs", ".elm"],
        line_comments: &["--"],
        block_comment: Some(("{-", "-}")),
        quotes: DOUBLE,
        keywords: "case class data deriving do else if import in infix instance let module newtype of qualified then type \
                   where",
        ..PLAIN
    },
    Language {
        files: &[".nix"],
        line_comments: HASH,
        block_comment: STARS,
        quotes: &[long_quote("''"), long_quote("\"")],
        keywords: "assert else false if import in inherit let null or rec then true with",
        ..PLAIN
    },
    Language {
        files: &[
            "CMakeLists.txt",
            ".cmake",
            "Dockerfile",
            "Containerfile",
            "Makefile",
            ".mk",
            "justfile",
        ],
        line_comments: HASH,
        keywords: "add cmd copy else elseif endforeach endfunction endif endmacro entrypoint env expose foreach from \
                   function if ifdef ifeq ifndef ifneq include label macro option project return run set user volume \
                   while workdir",
        ignores_case: true,
        ..PLAIN
    },
    Language {
        files: &[".css", ".scss", ".less"],
        line_comments: &["// "],
        block_comment: STARS,
        form: Form::Keys,
        keywords: "@import @media @font-face @keyframes @supports !important",
        ..PLAIN
    },
    Language {
        files: &[".json", ".jsonc", ".webmanifest"],
        line_comments: SLASHES,
        block_comment: STARS,
        quotes: DOUBLE,
        form: Form::Keys,
        keywords: "true false null",
        ..PLAIN
    },
    Language {
        files: &[
            ".toml",
            ".yaml",
            ".yml",
            ".ini",
            ".conf",
            ".cfg",
            ".desktop",
            ".service",
            ".timer",
            ".socket",
            ".target",
            ".properties",
            ".env",
            ".gitconfig",
            ".editorconfig",
            "Cargo.lock",
        ],
        line_comments: &["#", ";"],
        quotes: &[long_quote("\"\"\""), long_quote("'''"), quote("\""), quote("'")],
        form: Form::Keys,
        keywords: "true false null yes no on off",
        ..PLAIN
    },
    Language {
        files: &[
            ".html", ".htm", ".xml", ".svg", ".xhtml", ".ui", ".xsl", ".rss", ".plist", ".vue", ".svelte", ".csproj",
        ],
        block_comment: Some(("<!--", "-->")),
        form: Form::Markup,
        ..PLAIN
    },
    Language {
        files: &[".md", ".markdown", "README"],
        quotes: &[long_quote("```"), quote("`")],
        form: Form::Markdown,
        ..PLAIN
    },
    Language {
        files: &[".diff", ".patch"],
        quotes: &[],
        form: Form::Changes,
        ..PLAIN
    },
];

impl Language {
    /// Finds the language of a file by its name, or by the program its first line asks for.
    pub fn of_file(path: Option<&Path>, first_line: &str) -> Option<&'static Language> {
        let name = path.and_then(Path::file_name).unwrap_or_default().to_string_lossy();
        let has_name = |known: &&str| match known.strip_prefix('.') {
            Some(_) => name.ends_with(*known),
            None => name == **known,
        };
        let by_name = LANGUAGES.iter().find(|language| language.files.iter().any(&has_name));
        by_name.or_else(|| {
            let command = first_line.strip_prefix("#!")?;
            let mut words = command
                .split_whitespace()
                .map(|word| word.rsplit('/').next().unwrap_or(word));
            let program = words.find(|word| *word != "env" && !word.starts_with('-'))?;
            // Versions such as python3.14 belong to the same language.
            let program = program.trim_end_matches(|letter: char| letter.is_ascii_digit() || letter == '.');
            LANGUAGES.iter().find(|language| language.programs.contains(&program))
        })
    }

    pub fn is_keyword(&self, word: &str) -> bool {
        self.keywords.split_whitespace().any(|keyword| {
            if self.ignores_case {
                keyword.eq_ignore_ascii_case(word)
            } else {
                keyword == word
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(name: &str, first_line: &str) -> Option<&'static str> {
        Language::of_file(Some(Path::new(name)), first_line).map(|language| language.files[0])
    }

    #[test]
    fn names_and_first_lines_tell_the_language() {
        assert_eq!(of("/src/main.rs", ""), Some(".rs"));
        assert_eq!(of("CMakeLists.txt", ""), Some("CMakeLists.txt"));
        assert_eq!(of("notes.txt", ""), None);
        assert_eq!(of("tool", "#!/usr/bin/env -S python3.14 -I"), Some(".py"));
        assert_eq!(of("tool", "#!/bin/bash"), Some(".sh"));
        assert_eq!(of("tool", "plain text"), None);
    }
}
