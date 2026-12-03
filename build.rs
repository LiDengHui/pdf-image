use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is available"));
    let embedded_font_path = out_dir.join("embedded_zh_font.ttf");

    #[cfg(target_os = "windows")]
    {
        let candidates = [
            r"C:\Windows\Fonts\simhei.ttf",
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\simfang.ttf",
            r"C:\Windows\Fonts\simsunb.ttf",
            r"C:\Windows\Fonts\simsun.ttc",
        ];

        let copied = candidates
            .iter()
            .map(PathBuf::from)
            .find(|path| path.exists())
            .and_then(|path| fs::read(path).ok());

        match copied {
            Some(bytes) => {
                fs::write(&embedded_font_path, bytes).expect("write embedded chinese font");
            }
            None => {
                fs::write(&embedded_font_path, []).expect("write empty embedded font placeholder");
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        fs::write(&embedded_font_path, []).expect("write empty embedded font placeholder");
    }
}
