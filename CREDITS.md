# Credits

## Photos

All 20 photos come from Wikimedia Commons. They were cropped to 16:9 and kept at up to 3840×2160 (4K), the original size where it is smaller (`tools/fetch_scenes.py`); each stays under its original licence (CC BY-SA pictures are shared under the same licence). Thank you to every photographer.

| Picture | Author | Licence | Source |
|---|---|---|---|
| Kaaba | Richard Mortel | CC BY 2.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:The_Ka%27ba,_Great_Mosque_of_Mecca,_Saudi_Arabia_(1).jpg) |
| Makkah · clock tower | عباد ديرانية | CC BY-SA 3.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Mecca_at_night.jpg) |
| Madinah | TheHadiRahim | CC0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Wide_shot_of_the_Green_Dome_at_The_Prophet%27s_Mosque_(Al_Masjid-e-Nabawi).jpg) |
| Masjid Quba | Indonesiagood | CC BY 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Masjid_Quba_(Umroh_Ramadhan_2023)-1.jpg) |
| Al-Aqsa | Godot13 | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Al-Aqsa_Mosque_(Temple_Mount,_Jerusalem,_2008)_02.jpg) |
| Umayyad Mosque | Vyacheslav Argenberg | CC BY 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Damascus,_Syria,_The_Umayyad_Mosque,_Islamic_Architecture.jpg) |
| Córdoba | Holger Uwe Schmitt | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:%22Eine_beeindruckende_Mischung_aus_islamischer_und_christlicher_Architektur%22._20.jpg) |
| Kairouan | Ed Kirby | CC BY-SA 2.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Courtyard_of_the_Great_Mosque_of_Kairouan_-_cour_de_la_Grande_Mosqu%C3%A9e_de_Kairouan.jpg) |
| Sultan Hassan, Cairo | Mohammed Moussa | CC BY-SA 3.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Madrassa_of_Sultan_Hassan.jpg) |
| Hagia Sophia | Yair Haklai | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Exterior_of_Hagia_Sophia-.jpg) |
| Blue Mosque | Jorge Láscar | CC BY-SA 3.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Sultan_Ahmed_Mosque-Blue_Mosque-at_dusk.JPG) |
| Süleymaniye | Bernard Gagnon | CC BY-SA 3.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Domes_of_the_S%C3%BCleymaniye_Mosque.jpg) |
| Jama Masjid, Delhi | Jakub Hałun | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:20191203_Wielki_Meczet_w_Delhi_0700_6459_DxO.jpg) |
| Shat Gumbad, Bagerhat | মোয়ায মাহমুদ | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Sixty_Dome_Mosque,Bagerhat.jpg) |
| Star Mosque, Dhaka | Babul abdul malek | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:DG_21_-08_STAR_MOSQUE_DHAKA_IMG_3415.jpg) |
| Sultan Qaboos | Francesco Bini | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Muscat,_moschea_del_sultano_qaboos,_esterno_00,2.jpg) |
| Casablanca | Milamber's portfolio | CC BY 2.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Sunshine_on_mosque_Hassan_II_in_Casablanca,_Morocco_-_Flickr_-_Milamber%27s_portfolio.jpg) |
| Wadi Rum | Berthold Werner | CC BY-SA 3.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Wadi_Rum_BW_10.JPG) |
| Sahara | Thomas Fuhrmann | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Erg_Chebbi_sunset.jpg) |
| Desert night | Chrdoerr | CC BY-SA 4.0 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Mesmerising_natural_beauty_-_the_milky_way_and_the_desert_at_Al_Quaa.jpg) |

## Calligraphy

The hand-drawn writing on the drawn pictures, and the "Allahu Akbar" of the prayer moment, are public-domain (CC0) artworks from [FreeSVG](https://freesvg.org), traced again for this app. The scenes behind them are drawn by code in `tools/pictures/`.

## Fonts

All fonts are under the [SIL Open Font Licence 1.1](https://openfontlicense.org), downloaded as per-script subsets from [Fontsource](https://fontsource.org) (`tools/fetch_fonts.py`).

- **Arabic:** Noto Naskh Arabic, Scheherazade New, Lateef, Amiri, IBM Plex Sans Arabic, Tajawal, Almarai, Readex Pro, Cairo, Noto Kufi Arabic, Reem Kufi
- **Bangla:** Noto Sans Bengali, Hind Siliguri, Tiro Bangla, Baloo Da 2
- **English:** Geist, Manrope, Plus Jakarta Sans, Inter, Outfit, Sora, DM Sans, Urbanist, Fraunces, Playfair Display, Lora, JetBrains Mono

## Words and data

- **Prayer times:** the [Miqaat API](https://miqaat-dev.vercel.app) (calculations by the open-source *adhan* library).
- **Quran:** the [holy-quran](https://www.npmjs.com/package/holy-quran) library (MIT): Hafs text, English translation by Sahih International, and a Bangla translation. Surah names from [quran-meta](https://www.npmjs.com/package/quran-meta).
- **Hadith:** [hadith-api](https://github.com/fawazahmed0/hadith-api) by Fawaz Ahmed (Unlicense, public domain), with the gradings it carries.
- **Adhkar, duas, istighfar and durood:** *Hisn al-Muslim* (Fortress of the Muslim) by Sa'id ibn Wahf al-Qahtani, via [hisnmuslim.com](https://www.hisnmuslim.com).
- **City search:** [Open-Meteo geocoding](https://open-meteo.com/en/docs/geocoding-api) (CC BY 4.0).
