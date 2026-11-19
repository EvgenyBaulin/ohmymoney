//! Port of CoreSample/StarterLifestyleNames.swift.

use core_kit::kit::starter_language::{StarterLanguage, StarterTranslation};

use crate::starter_sets::Lifestyle;

impl Lifestyle {
    /// Display data for starter-set selection; provisional translations carry explicit metadata.
    pub fn translation(self, language: &str) -> StarterTranslation {
        let language = StarterLanguage::from_identifier(language);
        let names = Self::translations(language).or_else(|| Self::translations(StarterLanguage::En));
        let index = Lifestyle::ALL.iter().position(|case| *case == self);
        let text = names.zip(index).and_then(|(names, index)| names.get(index).copied()).unwrap_or(self.raw_value());
        StarterTranslation::new(text, language.translation_verification())
    }

    /// The names of every way of living in one language, in the order of `Lifestyle::ALL`.
    pub fn translations(language: StarterLanguage) -> Option<Vec<&'static str>> {
        let row = match language {
            StarterLanguage::En => "Student|Employed|Freelance|Family|Living alone|Living with a partner|With children",
            StarterLanguage::Ru => "Студент|Работаю по найму|Фриланс|Семья|Живу один|Живу с партнёром|Есть дети",
            StarterLanguage::Uk => "Студент|Працюю за наймом|Фриланс|Сім'я|Живу сам|Живу з партнером|Є діти",
            StarterLanguage::Be => "Студэнт|Працую па найме|Фрыланс|Сям'я|Жыву адзін|Жыву з партнёрам|Ёсць дзеці",
            StarterLanguage::Kk => {
                "Студент|Жалдамалы жұмыс|Фриланс|Отбасы|Жалғыз тұрамын|Серіктеспен тұрамын|Балаларым бар"
            }
            StarterLanguage::Uz => {
                "Talaba|Yollanma ish|Frilans|Oila|Yolgʻiz yashayman|Juftim bilan yashayman|Bolalarim bor"
            }
            StarterLanguage::Ky => {
                "Студент|Жалданып иштейм|Фриланс|Үй-бүлө|Жалгыз жашайм|Өнөктөшүм менен жашайм|Балдарым бар"
            }
            StarterLanguage::Tg => {
                "Донишҷӯ|Корманди кироя|Фриланс|Оила|Танҳо зиндагӣ мекунам|Бо шарик зиндагӣ мекунам|Фарзанд дорам"
            }
            StarterLanguage::Hy => {
                "Ուսանող|Վարձու աշխատող|Անկախ աշխատող|Ընտանիք|Ապրում եմ մենակ|Ապրում եմ զուգընկերոջ հետ|Ունեմ երեխաներ"
            }
            StarterLanguage::Ka => {
                "სტუდენტი|დაქირავებით ვმუშაობ|ფრილანსი|ოჯახი|მარტო ვცხოვრობ|პარტნიორთან ვცხოვრობ|მყავს შვილები"
            }
            StarterLanguage::Az => "Tələbə|Muzdlu işçi|Frilans|Ailə|Tək yaşayıram|Tərəfdaşımla yaşayıram|Uşaqlarım var",
            StarterLanguage::De => "Studium|Angestellt|Freiberuflich|Familie|Alleinlebend|Mit Partner|Mit Kindern",
            StarterLanguage::Fr => "Étudiant|Salarié|Indépendant|Famille|Vie en solo|Vie en couple|Avec enfants",
            StarterLanguage::Es => "Estudiante|Empleado|Autónomo|Familia|Vivo solo|Vivo en pareja|Con hijos",
            StarterLanguage::It => {
                "Studente|Dipendente|Libero professionista|Famiglia|Vivo da solo|Vivo in coppia|Con figli"
            }
            StarterLanguage::PortuguesePortugal => {
                "Estudante|Trabalhador por conta de outrem|Independente|Família|Vivo sozinho|Vivo em casal|Com filhos"
            }
            StarterLanguage::Pl => "Student|Pracownik|Freelancer|Rodzina|Mieszkam sam|Mieszkam z partnerem|Mam dzieci",
            StarterLanguage::Cs => "Student|Zaměstnanec|Na volné noze|Rodina|Bydlím sám|Bydlím s partnerem|Mám děti",
            StarterLanguage::Nl => "Student|In loondienst|Zelfstandig|Familie|Alleenwonend|Met partner|Met kinderen",
            StarterLanguage::Tr => {
                "Öğrenci|Ücretli çalışan|Serbest çalışan|Aile|Yalnız yaşıyorum|Partnerimle yaşıyorum|Çocuklarım var"
            }
            StarterLanguage::ChineseSimplified => "学生|雇员|自由职业|家庭|独居|与伴侣同住|有孩子",
            StarterLanguage::ChineseTraditional => "學生|受僱工作|自由工作|家庭|獨居|與伴侶同住|有孩子",
            StarterLanguage::Ja => "学生|会社員|フリーランス|家族|一人暮らし|パートナーと同居|子どもがいる",
            StarterLanguage::Ko => "학생|직장인|프리랜서|가족|혼자 거주|파트너와 거주|자녀 있음",
            StarterLanguage::Vi => "Sinh viên|Nhân viên|Tự do|Gia đình|Sống một mình|Sống cùng bạn đời|Có con",
            StarterLanguage::Id => {
                "Mahasiswa|Karyawan|Pekerja lepas|Keluarga|Tinggal sendiri|Tinggal bersama pasangan|Punya anak"
            }
            StarterLanguage::Th => "นักศึกษา|พนักงาน|ฟรีแลนซ์|ครอบครัว|อยู่คนเดียว|อยู่กับคู่รัก|มีลูก",
            StarterLanguage::Hi => "छात्र|नौकरीपेशा|फ़्रीलांस|परिवार|अकेले रहते हैं|साथी के साथ रहते हैं|बच्चे हैं",
            StarterLanguage::PortugueseBrazil => {
                "Estudante|Empregado|Autônomo|Família|Moro sozinho|Moro com parceiro|Tenho filhos"
            }
            StarterLanguage::Ar => "طالب|موظف|عمل حر|عائلة|أعيش وحدي|أعيش مع شريك|لدي أطفال",
            StarterLanguage::He => "סטודנט|שכיר|עצמאי|משפחה|גר לבד|גר עם בן זוג|עם ילדים",
        };
        Some(row.split('|').collect())
    }
}
