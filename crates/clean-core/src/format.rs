//! Affichage en français : « 39,1 Go », espace insécable entre le nombre et l'unité.

const KO: f64 = 1024.0;
const MO: f64 = KO * 1024.0;
const GO: f64 = MO * 1024.0;

/// Taille lisible, en unités de 1 024 comme l'Explorateur de Windows.
pub fn taille(octets: u64) -> String {
    let o = octets as f64;
    if o >= GO {
        format!("{}\u{a0}Go", virgule(o / GO, 1))
    } else if o >= MO {
        format!("{}\u{a0}Mo", virgule(o / MO, 0))
    } else if o >= KO {
        format!("{}\u{a0}Ko", virgule(o / KO, 0))
    } else if octets < 2 {
        format!("{octets}\u{a0}octet")
    } else {
        format!("{octets}\u{a0}octets")
    }
}

/// Entier avec espaces fines insécables entre milliers : « 3 103 932 ».
pub fn nombre(n: u64) -> String {
    let chiffres = n.to_string();
    let mut resultat = String::new();
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i).is_multiple_of(3) {
            resultat.push('\u{202f}');
        }
        resultat.push(c);
    }
    resultat
}

/// Date (UTC) d'un horodatage en secondes depuis 1970, pour les scripts : « 2026-12-04 ».
pub fn jour(secondes: u64) -> String {
    let (a, m, j) = civil(secondes / 86_400);
    format!("{a:04}-{m:02}-{j:02}")
}

/// Jour d'un FILETIME (centaines de nanosecondes depuis 1601), `None` pour zéro ou avant 1970.
pub fn jour_filetime(filetime: u64) -> Option<String> {
    const DE_1601_A_1970: u64 = 11_644_473_600;
    let secondes = (filetime / 10_000_000).checked_sub(DE_1601_A_1970)?;
    (secondes > 0).then(|| jour(secondes))
}

/// Date en toutes lettres : « 4 décembre 2026 ». `decalage` : minutes à ajouter à l'UTC (heure locale).
pub fn date(secondes: u64, decalage: i64) -> String {
    const MOIS: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    let local = (secondes as i64 + decalage * 60).max(0) as u64;
    let (a, m, j) = civil(local / 86_400);
    let j = if j == 1 { "1er".to_string() } else { j.to_string() };
    format!("{j}\u{a0}{}\u{a0}{a}", MOIS[(m - 1) as usize])
}

/// Jours depuis 1970 → (année, mois, jour), d'après l'algorithme de Howard Hinnant.
fn civil(jours: u64) -> (i64, u32, u32) {
    let z = jours as i64 + 719_468;
    let ere = z.div_euclid(146_097);
    let jde = z.rem_euclid(146_097);
    let ade = (jde - jde / 1460 + jde / 36_524 - jde / 146_096) / 365;
    let jda = jde - (365 * ade + ade / 4 - ade / 100);
    let mp = (5 * jda + 2) / 153;
    let j = (jda - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let a = ade + ere * 400 + i64::from(m <= 2);
    (a, m, j)
}

/// Durée en secondes, une décimale : « 1,4 s ».
pub fn duree(secondes: f64) -> String {
    format!("{}\u{a0}s", virgule(secondes, 1))
}

fn virgule(valeur: f64, decimales: usize) -> String {
    format!("{valeur:.decimales$}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailles() {
        assert_eq!(taille(0), "0\u{a0}octet");
        assert_eq!(taille(1), "1\u{a0}octet");
        assert_eq!(taille(2), "2\u{a0}octets");
        assert_eq!(taille(2048), "2\u{a0}Ko");
        assert_eq!(taille(312 * 1024 * 1024), "312\u{a0}Mo");
        assert_eq!(taille((39.1 * GO) as u64), "39,1\u{a0}Go");
    }

    #[test]
    fn dates() {
        assert_eq!(jour(0), "1970-01-01");
        // 4 décembre 2026, 0 h UTC ; 29 février 2024 ; 1er mars 2000.
        assert_eq!(jour(1_796_342_400), "2026-12-04");
        assert_eq!(jour(1_709_164_800), "2024-02-29");
        assert_eq!(date(951_868_800, 0), "1er\u{a0}mars\u{a0}2000");
        assert_eq!(date(1_796_342_400, 0), "4\u{a0}décembre\u{a0}2026");
        // 3 décembre à 21 h UTC : déjà le 4 en Nouvelle-Calédonie (UTC+11), encore le 3 à Paris.
        let soir = 1_796_342_400 - 3 * 3600;
        assert_eq!(date(soir, 11 * 60), "4\u{a0}décembre\u{a0}2026");
        assert_eq!(date(soir, 60), "3\u{a0}décembre\u{a0}2026");
    }

    #[test]
    fn nombres() {
        assert_eq!(nombre(3_103_932), "3\u{202f}103\u{202f}932");
        assert_eq!(nombre(42), "42");
    }
}
