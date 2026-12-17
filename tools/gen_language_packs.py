#!/usr/bin/env python3
"""Generates compact built-in language packs (TextMate grammar + language configuration +
IntelliSense seed) under `extensions/languages/`. Scope names follow docs/COLOR_RULEBOOK.md."""
import json, os, re

ROOT = os.path.join(os.path.dirname(__file__), "..", "extensions", "languages")

def lang(id, display, exts, comment, control, keywords, types, consts, filenames=(), block=None,
         strings=('"', "'"), hash_comment=False, indent=2, extra=()):
    return dict(id=id, display=display, exts=exts, comment=comment, control=control, keywords=keywords,
                types=types, consts=consts, filenames=list(filenames), block=block, strings=strings,
                indent=indent, extra=list(extra))

LANGS = [
    lang("dart", "Dart", [".dart"], "//", "if else switch case default for while do break continue return try catch finally throw await yield rethrow".split(),
         "abstract as async class const covariant late dynamic enum export extends extension external factory final get hide implements import in interface is library mixin new on operator part required sealed set show static super this typedef var with".split(),
         "int double num String bool List Map Set Future Stream Iterable Object void Never Function Type Record".split(), "true false null", block=("/*", "*/"), indent=2),
    lang("elixir", "Elixir", [".ex", ".exs"], "#", "if else unless case cond with for receive try catch rescue after raise throw".split(),
         "def defp defmodule defmacro defmacrop defstruct defprotocol defimpl defdelegate defguard defexception do end fn import require use alias quote unquote when in and or not".split(),
         "String Integer Float List Map Enum Atom Tuple Process GenServer Agent Task Stream".split(), "true false nil", indent=2),
    lang("haskell", "Haskell", [".hs", ".lhs"], "--", "if then else case of do where let in".split(),
         "module import qualified as hiding data type newtype class instance deriving infix infixl infixr foreign default forall".split(),
         "Int Integer Float Double Bool Char String Maybe Either IO Ordering Word Rational".split(), "True False Nothing Just Left Right", block=("{-", "-}"), indent=2),
    lang("scala", "Scala", [".scala", ".sc", ".sbt"], "//", "if else match case for while do return try catch finally throw yield".split(),
         "abstract class def extends final given implicit import lazy new object override package private protected sealed super this trait type using val var with enum export opaque inline".split(),
         "Int Long Double Float Boolean Char String Unit Any AnyRef Nothing Option List Map Set Seq Vector Either Try Future".split(), "true false null", block=("/*", "*/"), indent=2),
    lang("r", "R", [".r", ".R", ".rmd"], "#", "if else for while repeat break next return function switch tryCatch stop warning".split(),
         "library require source function in".split(), "numeric character logical integer complex list data.frame matrix factor vector".split(),
         "TRUE FALSE NULL NA NA_integer_ NA_real_ NA_character_ Inf NaN", indent=2),
    lang("julia", "Julia", [".jl"], "#", "if elseif else for while break continue return try catch finally throw do end begin let".split(),
         "module import using export function macro struct mutable abstract primitive type const global local where in isa baremodule quote".split(),
         "Int Int64 Float64 Bool String Char Vector Matrix Array Dict Set Tuple Symbol Nothing Any Number".split(), "true false nothing missing NaN Inf", block=("#=", "=#"), indent=4),
    lang("powershell", "PowerShell", [".ps1", ".psm1", ".psd1"], "#", "if elseif else switch foreach for while do until break continue return try catch finally throw trap".split(),
         "function filter param begin process end class enum using import-module workflow in".split(), "string int bool array hashtable object datetime".split(),
         "$true $false $null", block=("<#", "#>"), indent=4),
    lang("batch", "Batch", [".bat", ".cmd"], "REM", "if else for goto call exit".split(), "echo set setlocal endlocal shift pause title cd del copy move mkdir rmdir start".split(),
         [], "", indent=2),
    lang("latex", "LaTeX", [".tex", ".sty", ".cls", ".bib"], "%", [], "documentclass usepackage begin end section subsection subsubsection chapter paragraph newcommand renewcommand input include label ref cite textbf textit emph item".split(),
         [], "", indent=2, strings=()),
    lang("hcl", "HCL / Terraform", [".tf", ".tfvars", ".hcl"], "#", "if else for in".split(), "resource variable output module provider data locals terraform backend required_providers dynamic provisioner lifecycle".split(),
         "string number bool list map set object tuple any".split(), "true false null", block=("/*", "*/"), indent=2),
    lang("solidity", "Solidity", [".sol"], "//", "if else for while do break continue return try catch throw revert require assert emit".split(),
         "pragma import contract interface library abstract function modifier event error struct enum constructor fallback receive public private internal external pure view payable virtual override immutable constant memory storage calldata using is mapping returns new delete".split(),
         "address bool string bytes int uint int256 uint256 uint8 bytes32 mapping".split(), "true false", block=("/*", "*/"), indent=4),
    lang("svelte", "Svelte", [".svelte"], None, "if else each await then catch key".split(), "const debug html render snippet".split(), [], "", block=("<!--", "-->"), indent=2, extra=["svelte"]),
    lang("vue", "Vue", [".vue"], None, "v-if v-else v-else-if v-for v-show v-model v-bind v-on v-slot".split(), "template script style setup".split(), [], "", block=("<!--", "-->"), indent=2, extra=["vue"]),
    lang("prisma", "Prisma", [".prisma"], "//", [], "generator datasource model enum type view".split(), "String Int BigInt Float Decimal Boolean DateTime Json Bytes".split(), "true false null", indent=2),
    lang("glsl", "GLSL / HLSL", [".glsl", ".vert", ".frag", ".geom", ".comp", ".hlsl", ".fx"], "//", "if else for while do break continue return discard switch case default".split(),
         "uniform varying attribute in out inout const struct layout precision highp mediump lowp flat smooth centroid buffer shared cbuffer".split(),
         "void bool int uint float double vec2 vec3 vec4 ivec2 ivec3 ivec4 mat2 mat3 mat4 sampler2D samplerCube float2 float3 float4 float4x4 Texture2D SamplerState".split(), "true false", block=("/*", "*/"), indent=4),
    lang("diff", "Diff / Patch", [".diff", ".patch"], None, [], [], [], "", indent=2, strings=()),
]

def esc(words):
    return "|".join(re.escape(w) for w in words)

def grammar(L):
    id = L["id"]; p = []
    p.append({"include": "#comments"})
    if L["strings"]:
        p.append({"include": "#strings"})
    p.append({"include": "#numbers"})
    if id == "diff":
        p += [
            {"name": "markup.heading.diff", "match": r"^(?:diff --git|index|---|\+\+\+|@@).*$"},
            {"name": "markup.inserted.diff", "match": r"^\+.*$"},
            {"name": "markup.deleted.diff", "match": r"^-.*$"},
        ]
    if id == "latex":
        p += [
            {"name": "keyword.other.latex", "match": r"\\(?:" + esc(L["keywords"]) + r")\b"},
            {"name": "entity.name.function.latex", "match": r"\\[A-Za-z@]+"},
            {"name": "string.other.math.latex", "match": r"\$[^$\n]*\$"},
        ]
    if id in ("svelte", "vue"):
        p += [
            {"name": "entity.name.tag." + id, "match": r"</?[A-Za-z][A-Za-z0-9\-:.]*"},
            {"name": "punctuation." + id, "match": r"/?>"},
            {"name": "entity.other.attribute-name." + id, "match": r"[@:#a-zA-Z_][\w\-:.]*(?==)"},
            {"name": "keyword.control." + id, "match": r"\{[#:/@](?:" + esc(L["control"] + L["keywords"]) + r")\b|\b(?:v-[a-z\-]+)"},
        ]
    if id == "powershell":
        p.append({"name": "variable.other." + id, "match": r"\$[A-Za-z_][\w:]*"})
    if id == "r" or id == "julia":
        p.append({"name": "keyword.operator." + id, "match": r"<-|->|%[^%\s]*%|\|>"})
    if id == "elixir":
        p.append({"name": "constant.other.symbol.elixir", "match": r":[A-Za-z_][\w?!]*"})
        p.append({"name": "meta.attribute.elixir", "match": r"@[a-z_]\w*"})
    if id == "prisma" or id == "solidity":
        p.append({"name": "meta.decorator." + id, "match": r"@@?[A-Za-z_][\w.]*"})
    if id == "glsl":
        p.append({"name": "meta.preprocessor." + id, "match": r"^\s*#\s*\w+.*$"})
    if L["control"] and id not in ("svelte", "vue"):
        p.append({"name": f"keyword.control.{id}", "match": r"\b(?:" + esc(L["control"]) + r")\b"})
    if L["keywords"] and id not in ("latex", "svelte", "vue"):
        p.append({"name": f"keyword.other.{id}", "match": r"\b(?:" + esc(L["keywords"]) + r")\b"})
    if L["consts"]:
        p.append({"name": f"constant.language.boolean.{id}", "match": r"(?<![\w$])(?:" + esc(L["consts"].split()) + r")(?![\w])"})
    if L["types"]:
        p.append({"name": f"support.type.{id}", "match": r"\b(?:" + esc(L["types"]) + r")\b"})
    if id not in ("diff", "latex", "batch"):
        p.append({"name": f"entity.name.function.{id}", "match": r"\b[a-zA-Z_][\w]*(?=\s*\()"})
        p.append({"name": f"entity.name.type.{id}", "match": r"\b[A-Z][A-Za-z0-9_]*\b"})
        p.append({"name": f"keyword.operator.{id}", "match": r"=>|->|::|&&|\|\||==|!=|<=|>=|[-+*/%=<>!&|^~?:]"})
        p.append({"name": f"punctuation.{id}", "match": r"[()\[\]{};,.]"})
    comments = []
    if L["block"]:
        comments.append({"name": f"comment.block.{id}", "begin": re.escape(L["block"][0]), "end": re.escape(L["block"][1])})
    if L["comment"]:
        cm = r"\bREM\b.*$|::.*$" if id == "batch" else re.escape(L["comment"]) + r".*$"
        comments.append({"name": f"comment.line.{id}", "match": cm})
    strings = []
    if L["strings"]:
        for q in L["strings"]:
            qe = re.escape(q)
            strings.append({"name": f"string.quoted.{id}", "begin": qe, "end": qe,
                            "patterns": [{"name": "constant.character.escape." + id, "match": r"\\."}]})
    return {
        "name": L["display"], "scopeName": f"source.{id}", "patterns": p,
        "repository": {
            "comments": {"patterns": comments or [{"name": f"comment.line.{id}", "match": r"(?!x)x"}]},
            "strings": {"patterns": strings or [{"name": f"string.quoted.{id}", "match": r"(?!x)x"}]},
            "numbers": {"patterns": [{"name": f"constant.numeric.{id}", "match": r"\b(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?)\b"}]},
        },
    }

def config(L):
    c = {"comments": {}, "brackets": [["{", "}"], ["[", "]"], ["(", ")"]],
         "autoClosingPairs": [["{", "}"], ["[", "]"], ["(", ")"]], "surroundingPairs": [["{", "}"], ["[", "]"], ["(", ")"]],
         "indentSize": L["indent"]}
    if L["comment"]:
        c["comments"]["lineComment"] = L["comment"]
    if L["block"]:
        c["comments"]["blockComment"] = list(L["block"])
    for q in L["strings"]:
        c["autoClosingPairs"].append([q, q]); c["surroundingPairs"].append([q, q])
    return c

def package(L):
    id = L["id"]
    return {
        "name": f"slate-lang-{id}", "displayName": f"{L['display']} Language", "version": "1.0.0", "publisher": "slate",
        "description": f"{L['display']} syntax highlighting and built-in syntax validation.",
        "categories": ["Programming Languages"],
        "contributes": {
            "languages": [{"id": id, "aliases": [L["display"], id], "extensions": L["exts"], "filenames": L["filenames"], "configuration": "./language-configuration.json"}],
            "grammars": [{"language": id, "scopeName": f"source.{id}", "path": f"./syntaxes/{id}.tmLanguage.json"}],
            "intellisense": "./intellisense.json",
        },
    }

def main():
    for L in LANGS:
        d = os.path.join(ROOT, L["id"])
        os.makedirs(os.path.join(d, "syntaxes"), exist_ok=True)
        json.dump(package(L), open(os.path.join(d, "package.json"), "w"), indent=2)
        json.dump(config(L), open(os.path.join(d, "language-configuration.json"), "w"), indent=2)
        json.dump(grammar(L), open(os.path.join(d, "syntaxes", f"{L['id']}.tmLanguage.json"), "w"), indent=2)
        kw = (L["control"] + L["keywords"])[:12]
        json.dump({"completions": [{"label": k, "kind": "keyword"} for k in kw], "outlinePatterns": []},
                  open(os.path.join(d, "intellisense.json"), "w"), indent=2)
    print(f"generated {len(LANGS)} language packs")

if __name__ == "__main__":
    main()
