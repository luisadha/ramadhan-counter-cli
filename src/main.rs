// Hitung mundur menuju Ramadan (perkiraan hisab, bukan penetapan resmi).
use getopts::Options; // pembaca opsi seperti -n 3 atau --zona 7
use std::io::Write; // untuk flush() pada mode live
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, process, thread};

const DETIK_SEHARI: i64 = 86_400;
const JDN_1970: i64 = 2_440_588; // nomor hari Julian (JDN) untuk 1 Januari 1970

// Mengubah 1 Ramadan tahun Hijriah `h` menjadi JDN memakai kalender Islam
// tabular (rata-rata). Hasilnya bisa selisih 1-2 hari dari rukyat/sidang isbat.
fn jdn_awal_ramadan(h: i64) -> i64 {
    let hari_tahun_lalu = (h - 1) * 354 + (3 + 11 * h) / 30; // termasuk kabisat
    let hari_sebelum_ramadan = 236; // total 8 bulan: Muharram s.d. Syakban
    1_948_440 + hari_tahun_lalu + hari_sebelum_ramadan
}

// Mengubah JDN menjadi (tahun, bulan, tanggal) Masehi.
fn ke_masehi(jdn: i64) -> (i64, i64, i64) {
    let a = jdn + 32_044;
    let b = (4 * a + 3) / 146_097;
    let c = a - 146_097 * b / 4;
    let d = (4 * c + 3) / 1_461;
    let e = c - 1_461 * d / 4;
    let m = (5 * e + 2) / 153;
    let tanggal = e - (153 * m + 2) / 5 + 1;
    let bulan = m + 3 - 12 * (m / 10);
    let tahun = 100 * b + d - 4_800 + m / 10;
    (tahun, bulan, tanggal)
}

// Format tanggal agar enak dibaca, contoh: "Senin, 8 Februari 2027".
fn format_tanggal(jdn: i64) -> String {
    const HARI: [&str; 7] = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
    const BULAN: [&str; 12] = [
        "Januari", "Februari", "Maret", "April", "Mei", "Juni",
        "Juli", "Agustus", "September", "Oktober", "November", "Desember",
    ];
    let (t, b, h) = ke_masehi(jdn);
    format!("{}, {} {} {}", HARI[(jdn % 7) as usize], h, BULAN[(b - 1) as usize], t)
}

// Waktu sekarang dalam detik sejak 1970, sudah digeser ke zona waktu pengguna.
fn sekarang(zona: i64) -> i64 {
    let utc = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("jam sistem sebelum 1970");
    utc.as_secs() as i64 + zona * 3_600
}

// Mengambil nilai angka dari sebuah opsi; pakai `bawaan` jika opsi tidak diisi.
fn angka(m: &getopts::Matches, nama: &str, bawaan: i64, min: i64, maks: i64) -> i64 {
    let Some(teks) = m.opt_str(nama) else { return bawaan };
    match teks.parse::<i64>() {
        Ok(n) if (min..=maks).contains(&n) => n,
        _ => {
            eprintln!("Nilai -{nama} harus angka {min} s.d. {maks}, bukan '{teks}'");
            process::exit(1);
        }
    }
}

fn main() {
    // 1. Daftarkan semua opsi: (huruf pendek, nama panjang, keterangan, contoh isi)
    let args: Vec<String> = env::args().collect();
    let mut opts = Options::new();
    opts.optflag("h", "help", "tampilkan bantuan");
    opts.optopt("n", "jumlah", "banyaknya Ramadan ditampilkan (bawaan 1)", "N");
    opts.optopt("t", "tahun", "mulai dari tahun Masehi ini", "TAHUN");
    opts.optopt("z", "zona", "selisih jam dari UTC: WIB 7, WITA 8, WIT 9 (bawaan 8)", "JAM");
    opts.optopt("k", "koreksi", "geser tanggal -2 s.d. 2 hari", "HARI");
    opts.optflag("l", "live", "hitung mundur berjalan tiap detik");

    // 2. Baca argumen (args[0] adalah nama program, jadi dilewati)
    let m = match opts.parse(&args[1..]) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Kesalahan: {e}. Coba --help");
            process::exit(1);
        }
    };
    if m.opt_present("h") {
        print!("{}", opts.usage("Pemakaian: ramadan [opsi]"));
        return;
    }

    let jumlah = angka(&m, "n", 1, 1, 100);
    let zona = angka(&m, "z", 8, -12, 14);
    let koreksi = angka(&m, "k", 0, -2, 2);

    // 3. Tentukan hari ini dan batas tahun (bawaan: tahun ini)
    let hari_ini = JDN_1970 + sekarang(zona).div_euclid(DETIK_SEHARI);
    let tahun_ini = ke_masehi(hari_ini).0;
    let mulai = angka(&m, "t", tahun_ini, tahun_ini, 9999);

    // 4. Buat daftar Ramadan: coba tiap tahun Hijriah, buang yang sudah lewat.
    // Hasilnya pasangan (tahun Hijriah, JDN 1 Ramadan).
    let daftar: Vec<(i64, i64)> = (1_448..)
        .map(|h| (h, jdn_awal_ramadan(h) + koreksi))
        .filter(|&(_, jdn)| jdn > hari_ini && ke_masehi(jdn).0 >= mulai)
        .take(jumlah as usize)
        .collect();

    // 5. Cetak hasilnya
    println!("Hari ini: {}\n", format_tanggal(hari_ini));
    for &(h, jdn) in &daftar {
        println!("Ramadan {h} H : {} ({} hari lagi)", format_tanggal(jdn), jdn - hari_ini);
    }
    println!("\n*Perkiraan hisab; awal puasa resmi mengikuti penetapan setempat.");

    // 6. Mode live: hitung mundur ke pukul 00:00 pada tanggal Ramadan pertama
    if m.opt_present("l") {
        let (h, jdn) = daftar[0]; // aman: jumlah minimal 1
        let target = (jdn - JDN_1970) * DETIK_SEHARI;
        println!("Tekan Ctrl+C untuk berhenti.");
        loop {
            let sisa = (target - sekarang(zona)).max(0);
            // \r kembali ke awal baris, sehingga angka diperbarui di tempat
            print!(
                "\rMenuju Ramadan {h} H: {} hari {:02}:{:02}:{:02} ",
                sisa / DETIK_SEHARI,
                sisa % DETIK_SEHARI / 3_600,
                sisa % 3_600 / 60,
                sisa % 60
            );
            std::io::stdout().flush().ok();
            if sisa == 0 {
                println!("\nMarhaban ya Ramadan!");
                break;
            }
            thread::sleep(Duration::from_secs(1));
        }
    }
}
