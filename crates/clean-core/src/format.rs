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
        assert_eq!(taille(0), "0\u{a0}octets");
        assert_eq!(taille(2048), "2\u{a0}Ko");
        assert_eq!(taille(312 * 1024 * 1024), "312\u{a0}Mo");
        assert_eq!(taille((39.1 * GO) as u64), "39,1\u{a0}Go");
    }

    #[test]
    fn nombres() {
        assert_eq!(nombre(3_103_932), "3\u{202f}103\u{202f}932");
        assert_eq!(nombre(42), "42");
    }
}
