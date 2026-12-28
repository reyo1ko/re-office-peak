//! 画面なしで描画を確かめる: cargo run -p office-render --example render -- 入力ファイル 出力フォルダ [パスワード]
use office_render::engine::*;
use std::time::Instant;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let t = Instant::now();
    use_system_fonts();
    println!("fonts {:?}", t.elapsed());
    let t = Instant::now();
    let (doc, meta) = open_document_with_password(args[1].as_ref(), args.get(3).map(String::as_str)).unwrap();
    println!("open {:?}", t.elapsed());
    let jobs: Vec<Job> = match &meta {
        Meta::Book { sheets, .. } => sheets
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.name.is_empty())
            .map(|(sheet, s)| {
                println!("{s:?}");
                Job::Sheet(SheetView { sheet, x: 0., y: 0., width: 1300., height: 800., scale: 1.0 })
            })
            .collect(),
        Meta::Deck { slides, width, height } => {
            println!("{width}x{height}");
            (0..slides.len()).map(|index| Job::Slide { index, scale: 1.0 }).collect()
        }
    };
    for (n, job) in jobs.into_iter().enumerate() {
        for pass in 0..2 {
            let t = Instant::now();
            match render(&doc, job) {
                Ok((image, _, notes)) => {
                    println!("{n} pass{pass} {:?} {}x{} {notes:?}", t.elapsed(), image.width, image.height);
                    let out = std::fs::File::create(format!("{}/{n:02}.png", args[2])).unwrap();
                    let mut enc = png::Encoder::new(out, image.width as u32, image.height as u32);
                    enc.set_color(png::ColorType::Rgba);
                    enc.write_header().unwrap().write_image_data(&image.rgba).unwrap();
                }
                Err(e) => println!("{n} ERROR {e}"),
            }
        }
    }
}
