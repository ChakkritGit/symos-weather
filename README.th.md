# แอปสภาพอากาศของ SymOS

[English](README.md)

แอปสภาพอากาศของ SymOS และตัวอย่างแรกของโปรแกรมที่เขียนด้วย SymKit แสดงอากาศตอนนี้ รายชั่วโมงในวันถัดไป และอีก 10 วัน
ของสถานที่ที่บันทึกไว้

![แอปสภาพอากาศในโหมดสว่าง](docs/weather-th.png)

SymKit เขียนแนวเดียวกับ Jetpack Compose และ SwiftUI แต่เป็น Rust ธรรมดา: ฟังก์ชันหนึ่งบอกว่าหน้าต่างมีอะไรทีละบรรทัด
แล้วทำงานใหม่เมื่อมีอะไรเปลี่ยน

## อ่านโค้ดอย่างไร

เริ่มที่ `src/screens/home.rs` ซึ่งเป็นหน้าต่างทั้งหมดจากบนลงล่าง

### 1. หน้าต่างคือชิ้นส่วนที่วางเรียงกัน

```rust
column(|| {
    self.title_bar();
    scroll(|| {
        self.name(&s);
        self.tabs();
        self.cards(&s);
        self.sheet(&s);
    });
});
```

ส่วนหนึ่งของหน้าต่างคือฟังก์ชันธรรมดา ส่วน `for` และ `if` ก็เป็นของ Rust เอง

### 2. หน้าตาเขียนต่อท้ายชิ้นส่วน

```rust
row(|| {
    text(place.name()).large_title().fit();
    text(("today", "วันนี้")).large_title().secondary();
});
```

`large_title`, `headline`, `caption` กำหนดขนาด น้ำหนัก และระยะบรรทัดให้ `.fit()` ย่อตัวอักษรเมื่อที่ไม่พอ และแต่งต่อได้อีก
เช่น `.headline().font_size(20).color(theme().accent)`

### 3. การคลิกแก้ค่าในโปรแกรมตรง ๆ

```rust
tab(&name, i == self.shown)
    .context_menu(|| self.place_menu(i))
    .on_click(|| self.show(i));
```

หน้าต่างวาดใหม่เอง ข้อความที่พิมพ์ก็เข้าไปอยู่ในตัวแปรของโปรแกรมแบบเดียวกัน

```rust
search_bar(("Search for a place", "ค้นหาสถานที่"), &mut self.search.words)
    .on_submit(|| self.add_first())
    .popover(open, || self.results());
```

### 4. ชิ้นส่วนของเราเองคือฟังก์ชันที่คืน `Node`

```rust
/// A name on a pill, one of a few of which one is shown
pub fn tab(name: &str, shown: bool) -> Node {
    let t = theme();
    let tab = text(name).caption().medium().padding_horizontal(14).corner_radius(16);
    if shown { tab.background(t.card) } else { tab.border(1, t.strong).hoverable() }
}
```

ใส่ params ได้ตามต้องการ และคนเรียกแต่งต่อได้อีก: `tab("Bangkok", true).padding_top(8)`

### 5. ภาพวาดเป็นไฟล์

```rust
icon(svg!("wind"));      // assets/icons/wind.svg
icon(Icons::Search);     // one of the system's own
```

ถ้าเรียกชื่อที่ไม่มีไฟล์ จะบิลด์ไม่ผ่านและบอกว่าขาดไฟล์ไหน ไฟล์ทั้งหมดรวมอยู่ในตัวโปรแกรม

### 6. ข้อความเขียนเป็นคู่

`("Search for a place", "ค้นหาสถานที่")` คือข้อความเดียวในสองภาษา ระบบเลือกแสดงตามภาษาของเครื่อง

## โครงสร้างโปรเจกต์

```text
weather/
  symapp.json          id ชื่อ สี และสิทธิ์ใน SymOS
  Cargo.toml           ชื่อ รุ่น และสิ่งที่ใช้ build
  assets/icons/        ไอคอนเส้น และท้องฟ้าของทั้งสองโหมด
  src/
    main.rs            ตัวโปรแกรม: สถานที่ เวลาที่ขอข้อมูลใหม่ เมนู
    screens/home.rs    หน้าต่าง
    components/        ชิ้นส่วนของหน้าต่าง: การ์ด กราฟ วันถัดไป หน้าปัด
    data/              ดึงและอ่านรายงาน สถานที่ หน่วย และถ้อยคำ
```

เป็น package ของ Cargo ตามมาตรฐานของ Rust เครื่องมือและ editor ของ Rust จึงใช้ได้ทันที มีไฟล์ของ SymOS เองไฟล์เดียวคือ
`symapp.json` โปรแกรมเล็ก ๆ ใช้แค่ `Cargo.toml`, `symapp.json` และ `src/main.rs`

## การติดตั้ง

SymOS มีแอปสภาพอากาศอยู่แล้วจึงไม่จำเป็นต้องติดตั้ง แพ็กเกจใน
[Releases](https://github.com/ChakkritGit/symos-weather/releases) มีไว้เป็นตัวอย่างว่าโปรแกรมของ SymOS แจกจ่ายอย่างไร:
ไฟล์ `.symapp` ไฟล์เดียวที่ผู้พัฒนาลงลายเซ็น เปิดจากแอปไฟล์ หรือในเทอร์มินัล

```sh
symos-install --trust org.symos.weather-0.1.2.symapp
```

ตัวที่ติดตั้งแบบนี้ทำงานใน sandbox และต้องใช้ SymOS 0.2 เพราะ sandbox ของ 0.1 ทำให้ติดต่อบริการอากาศไม่ได้ โปรแกรมข้างใน
คือ `bin/weather` ไม่มีนามสกุล เหมือนโปรแกรมทั่วไปบน Linux

## การ build

ต้องมี Rust, Linux ที่ใช้ Wayland และ SymKit ซึ่งจะเปิดเป็นสาธารณะพร้อม SymKit SDK 1.0 ก่อนถึงตอนนั้น dependency ใน
`Cargo.toml` ดึงได้เฉพาะผู้ที่อ่าน repository ของ SymOS ได้

```sh
cargo test
cargo run -- demo clear
```

`demo clear` แสดงอากาศสมมุติและไม่ติดต่อเซิร์ฟเวอร์

## ข้อมูลอากาศมาจากไหน

ในไทยจาก [Thai Weather](https://thai-weather.chakkritton.com/) (MET Norway, Air4Thai) ส่วนความชื้นและความกดอากาศรายวันจาก
Open-Meteo ที่อื่นทั้งหมดจาก
[Open-Meteo](https://open-meteo.com/) ชื่อสถานที่จาก GeoNames

สัญญาอนุญาต MIT ดู [LICENSE](LICENSE)
