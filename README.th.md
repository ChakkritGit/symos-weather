# แอปสภาพอากาศของ SymOS

[English](README.md)

แอปสภาพอากาศของ SymOS และตัวอย่างแรกของโปรแกรมที่เขียนด้วย SymKit แสดงอากาศตอนนี้ รายชั่วโมงในวันถัดไป และอีก 10 วัน
ของสถานที่ที่บันทึกไว้

![แอปสภาพอากาศในโหมดสว่าง](docs/weather-th.png)

SymKit เขียนแนวเดียวกับ Jetpack Compose และ SwiftUI แต่เป็น Rust ธรรมดา: ฟังก์ชันหนึ่งบอกว่าหน้าต่างมีอะไรทีละบรรทัด
แล้วทำงานใหม่เมื่อมีอะไรเปลี่ยน ไม่ต้องใช้ macro และไม่ต้องส่งข้อความไปมา

## อ่านโค้ดอย่างไร

เริ่มที่ `src/view.rs` ซึ่งเป็นหน้าต่างทั้งหมดจากบนลงล่าง มีหลักคิด 5 ข้อ

### 1. หน้าต่างคือชิ้นส่วนที่วางเรียงกัน

`column` วางต่อกันลงมา `row` วางข้างกัน `grid` วางเป็นช่อง และ `scroll` เลื่อนได้เมื่อมีมากกว่าที่ว่าง

```rust
column(|| {
    self.bar();
    scroll(|| {
        self.heading(&s);
        grid(168, || {
            self.hero(&s);
            for card in cards {
                self.card(card, &s, light.0);
            }
        })
        .columns(2, 5);
        self.sheet(&s);
    });
});
```

ส่วนหนึ่งของหน้าต่างคือฟังก์ชันธรรมดา ส่วน `for` และ `if` ก็เป็นของ Rust เอง

### 2. หน้าตาเขียนต่อท้ายชิ้นส่วน

```rust
text(label).font(12.5, 17, 500).max_lines(1).centered().size(w, 30).corner_radius(15).background(t.card)
```

`theme()` มีสีของโหมดที่ผู้ใช้เลือก สว่างหรือมืด จึงไม่ต้องเขียนสองรอบ

### 3. การคลิกแก้ค่าในโปรแกรมตรง ๆ

```rust
tile.on_click(|| self.measure = m);
```

หน้าต่างวาดใหม่เอง ข้อความที่พิมพ์ก็เข้าไปอยู่ในตัวแปรของโปรแกรมแบบเดียวกัน

```rust
search_bar(("Search for a place", "ค้นหาสถานที่"), &mut self.search.words)
    .on_submit(|| self.add_first())
    .popover(open, || self.results())
    .on_dismiss(|| self.search = Search::default());
```

### 4. ข้อความเขียนเป็นคู่

`("Search for a place", "ค้นหาสถานที่")` คือข้อความเดียวในสองภาษา ระบบเลือกแสดงตามภาษาของเครื่อง

### 5. สิ่งที่ไม่มีชิ้นส่วนให้ วาดเองได้

`canvas` และ `draw_behind` ให้พื้นที่สำหรับวาด เช่น เส้นทางของดวงอาทิตย์ หน้าปัดอุณหภูมิ และกราฟ

```rust
canvas(|ui, [x, y, w, _]| sky::draw(ui.c, Sky::PartlyCloudy, false, ui.theme.dark, [x, y, w])).size(22, 22);
```

## โครงสร้างโปรเจกต์

โปรแกรม SymKit คือ package ของ Cargo ตามมาตรฐานของ Rust เครื่องมือและ editor ของ Rust จึงใช้ได้ทันที มีไฟล์ของ SymOS
เองไฟล์เดียวคือ `symapp.json`

```text
weather/
  Cargo.toml      ชื่อ รุ่น และสิ่งที่ใช้ build
  Cargo.lock      รุ่นที่แน่นอนของทุกอย่าง
  symapp.json     id ชื่อ สี และสิทธิ์ใน SymOS
  src/
    main.rs       ตัวโปรแกรมและสิ่งที่มันจำ
    view.rs       หน้าต่าง
    ...           เรื่องอื่น เรื่องละไฟล์
```

โปรแกรมเล็ก ๆ ใช้แค่ `Cargo.toml`, `symapp.json` และ `src/main.rs` ส่วนในโปรแกรมนี้:

| ไฟล์ | หน้าที่ |
| --- | --- |
| `src/view.rs` | หน้าต่าง |
| `src/drawn.rs`, `src/chart.rs`, `src/sky.rs` | ส่วนที่วาดเอง: หน้าปัด แสง กราฟ ท้องฟ้า |
| `src/words.rs`, `src/measure.rs` | การเขียนค่าในสองภาษาและสองระบบหน่วย |
| `src/main.rs` | ตัวโปรแกรม: สถานที่ เวลาที่ขอข้อมูลใหม่ เมนู |
| `src/fetch.rs`, `src/report.rs` | ขอและอ่านรายงานอากาศ |
| `src/places.rs` | สถานที่ที่บันทึกไว้ |
| `src/demo.rs` | อากาศสมมุติสำหรับภาพและเทส |
| `symapp.json` | id ชื่อ สี และสิทธิ์ของโปรแกรม (`network`) |

## การติดตั้ง

SymOS มีแอปสภาพอากาศอยู่แล้วจึงไม่จำเป็นต้องติดตั้ง แพ็กเกจใน
[Releases](https://github.com/ChakkritGit/symos-weather/releases) มีไว้เป็นตัวอย่างว่าโปรแกรมของ SymOS แจกจ่ายอย่างไร:
ไฟล์ `.symapp` ไฟล์เดียวที่ผู้พัฒนาลงลายเซ็น เปิดจากแอปไฟล์ หรือในเทอร์มินัล

```sh
symos-install --trust org.symos.weather-0.1.0.symapp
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

ในไทยจาก [Thai Weather](https://thai-weather.chakkritton.com/) (MET Norway, Air4Thai) ที่อื่นจาก
[Open-Meteo](https://open-meteo.com/) ชื่อสถานที่จาก GeoNames

สัญญาอนุญาต MIT ดู [LICENSE](LICENSE)
