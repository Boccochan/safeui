use oxc_allocator::Allocator;
use oxc_codegen::Codegen;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};
use std::path::Path;
fn main() {
    let src = r#"
interface Tile { n: number }
enum Color { Red, Blue }
type Id = `d${number}`;
const f = <T,>(x: T, n?: number): T => x;
class C<T> { private v: T; constructor(public readonly n: number, v: T) { this.v = v; } }
export const tile = (n: number): Tile => ({ n });
const x = f<string>("a") as string;
console.log(Color.Blue, new C(1, "z").n, x!, tile(3).n satisfies number);
"#;
    let alloc = Allocator::default();
    let path = Path::new("a.ts");
    let st = SourceType::from_path(path).unwrap();
    let ret = Parser::new(&alloc, src, st).parse();
    let mut program = ret.program;
    let sem = SemanticBuilder::new().build(&program);
    let scoping = sem.semantic.into_scoping();
    let t = Transformer::new(&alloc, path, &TransformOptions::default());
    let r = t.build_with_scoping(scoping, &mut program);
    let _ = &r;
    println!("{}", Codegen::new().build(&program).code);
}
