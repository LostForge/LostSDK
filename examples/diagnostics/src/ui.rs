//! All coordinates are for the SDK's 1920 x 1080 surface.
use super::model::{PAD, ResultCode, SOUND, Session, VIDEO};
use orbis::gfx::{Rgba8, Surface};

const BG: Rgba8 = [11, 17, 29, 255];
const PANEL: Rgba8 = [21, 31, 48, 255];
const RULE: Rgba8 = [46, 62, 84, 255];
const INK: Rgba8 = [235, 241, 249, 255];
const SOFT: Rgba8 = [161, 182, 206, 255];
const MINT: Rgba8 = [99, 239, 191, 255];
const GOLD: Rgba8 = [255, 198, 96, 255];
const RED: Rgba8 = [255, 112, 116, 255];
const BLUE: Rgba8 = [119, 180, 255, 255];

fn badge(s: &mut Surface<'_>, y: isize, state: ResultCode, host: bool) {
    let (text, color) = match state {
        ResultCode::Pass => ("OK", MINT),
        ResultCode::Fail(_) => ("FALHA", RED),
        ResultCode::Pending if host => ("NAO TESTADO", SOFT),
        ResultCode::Pending => ("PENDENTE", GOLD),
    };
    s.draw_text(1800 - text.len() as isize * 18, y, text, 3, color);
}

pub fn draw(mut s: Surface<'_>, app: &Session, host: bool) {
    s.clear(BG);
    // Brand mark and session header.
    s.fill_rect(80, 70, 20, 66, MINT);
    s.fill_rect(100, 116, 48, 20, MINT);
    s.fill_rect(112, 70, 36, 34, BLUE);
    s.draw_text(180, 79, "LOSTSDK", 7, INK);
    s.fill_rect(520, 72, 3, 57, RULE);
    s.draw_text(560, 86, "DIAGNOSTICO", 5, SOFT);
    let (mode, color) = if host {
        ("MODO PC", BLUE)
    } else if cfg!(shadps4) {
        ("MODO SHADPS4", GOLD)
    } else {
        ("MODO ORBIS", GOLD)
    };
    s.draw_text(1838 - mode.len() as isize * 24, 84, mode, 4, color);
    s.fill_rect(80, 176, 1760, 2, RULE);

    // The first panel summarizes independent checks. Errors preserve their cause.
    s.fill_rect(80, 212, 738, 716, PANEL);
    s.draw_text(118, 252, "SISTEMA", 5, INK);
    for (n, (&label, &outcome)) in super::probes::NAMES.iter().zip(&app.auto).enumerate() {
        let y = 354 + 68 * n as isize;
        s.fill_rect(118, y - 21, 660, 1, RULE);
        let pass = outcome == ResultCode::Pass;
        let color = if pass { MINT } else { RED };
        s.fill_rect(118, y, 8, 22, color);
        s.draw_text(150, y, label, 3, INK);
        if let ResultCode::Fail(reason) = outcome {
            s.draw_text(150, y + 27, reason, 2, RED);
        }
        s.draw_text(
            if pass { 742 } else { 688 },
            y,
            if pass { "OK" } else { "FALHA" },
            3,
            color,
        );
    }
    for (n, result) in app.auto.iter().enumerate() {
        let color = if *result == ResultCode::Pass {
            MINT
        } else {
            RED
        };
        s.fill_rect(514 + n as isize * 34, 259, 26, 18, color);
    }

    // Color order, motion and stereo channel identification.
    let x = 854;
    for (y, height) in [(212, 222), (454, 192), (666, 262)] {
        s.fill_rect(x, y, 986, height, PANEL);
    }
    s.draw_text(894, 244, "VIDEO", 4, INK);
    badge(&mut s, 248, app.devices[VIDEO], host);
    for (i, rgb) in [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255; 4],
    ]
    .iter()
    .enumerate()
    {
        s.fill_rect(894 + i as isize * 226, 298, 226, 54, *rgb);
    }
    let t = app.frames % 300;
    let marker = 894 + ((150 - t.abs_diff(150)) * 880 / 150) as isize;
    s.fill_rect(marker, 295, 24, 60, BG);
    s.draw_text(894, 378, "VERMELHO / VERDE / AZUL / BRANCO", 3, SOFT);

    s.draw_text(894, 486, "AUDIO", 4, INK);
    badge(&mut s, 490, app.devices[SOUND], host);
    for (i, name) in ["ESQUERDO", "DIREITO"].iter().enumerate() {
        let start = 894 + i as isize * 456;
        let color = if i == 0 { BLUE } else { MINT };
        s.draw_text(start, 566, name, 3, color);
        for j in 0..24 {
            let h = 4 + ((j * 19 + 5) % 17) as usize;
            s.fill_rect(start + 168 + j * 10, 576 - h as isize, 6, h * 2, color);
        }
    }

    s.draw_text(894, 700, "CONTROLE", 4, INK);
    badge(&mut s, 704, app.devices[PAD], host);
    for (i, (&label, done)) in ["D-PAD", "STICK L", "STICK R", "L2", "R2"]
        .iter()
        .zip(app.input.checks())
        .enumerate()
    {
        let x = 894 + i as isize * 183;
        s.fill_rect(x, 768, 168, 7, if done { MINT } else { RULE });
        s.draw_text(x, 792, label, 3, if done { MINT } else { SOFT });
    }
    let input = if host {
        "DISPOSITIVOS EXIGEM CONSOLE"
    } else if app.devices[PAD] == ResultCode::Pass {
        "MOVIMENTOS DETECTADOS"
    } else if app.input.connected {
        "USE AS 4 DIRECOES, GIRE OS STICKS E APERTE L2/R2"
    } else {
        "AGUARDANDO CONTROLE"
    };
    s.draw_text(894, 858, input, 3, SOFT);

    let hint = if host {
        "SOMENTE TESTES LOCAIS  /  COMPATIBILIDADE PS4 NAO VERIFICADA"
    } else if app.devices[VIDEO] == ResultCode::Pending {
        "VIDEO CORRETO?   X SIM   O NAO"
    } else if app.devices[SOUND] == ResultCode::Pending {
        "OUVIU ESQ. E DIR.?   X SIM   O NAO"
    } else {
        "CONFIRMACOES ENCERRADAS"
    };
    s.draw_text(80, 980, hint, 3, if host { SOFT } else { GOLD });
    if !host {
        s.draw_text(1060, 980, "TRIANGULO REPETIR SOM   OPTIONS SAIR", 3, INK);
    }
}

#[test]
fn color_bars_and_motion() {
    use orbis::gfx::{HEIGHT, WIDTH};
    let mut buf = alloc::vec![[0;4];WIDTH*HEIGHT];
    let mut app = Session::run(0);
    draw(
        Surface::new(&mut buf, WIDTH, HEIGHT, WIDTH).unwrap(),
        &app,
        true,
    );
    assert_eq!(buf[305 * WIDTH + 900], BG);
    assert_eq!(buf[305 * WIDTH + 1150], [0, 255, 0, 255]);
    assert_eq!(buf[305 * WIDTH + 1420], [0, 0, 255, 255]);
    app.frames = 150;
    draw(
        Surface::new(&mut buf, WIDTH, HEIGHT, WIDTH).unwrap(),
        &app,
        false,
    );
    assert_eq!(buf[305 * WIDTH + 900], [255, 0, 0, 255]);
}
