import Foundation

/// Words with one usual spelling, whatever the sound rules say. Most are English words that tinyasr writes in
/// Tamil letters.
enum KnownWords {
    static func spelling(of word: String) -> String? {
        if let spelling = spellings[word] { return spelling }
        for ending in endings {
            guard let stem = word.removing(ending.tamil) else { continue }
            if let spelling = spellings[ending.replacesVowelRemover ? stem + vowelRemover : stem] {
                return spelling + ending.typed
            }
        }
        return nil
    }

    private static let vowelRemover = "\u{0BCD}"

    /// Tamil endings that people add to English words: "ஆபீஸுக்கு" is "officeku".
    private static let endings: [(tamil: String, typed: String, replacesVowelRemover: Bool)] = [
        ("லேருந்து", "lerundhu", false),
        ("ுக்கு", "ku", true),
        ("க்கு", "ku", false),
        ("தான்", "dhaan", false),
        ("ுல", "la", true),
        ("ல", "la", false),
        ("ஸ்", "s", false),
        ("யா", "a", false),
        ("ா", "a", true),
        ("ு", "", true),
    ]

    private static let spellings: [String: String] = {
        let lines = table.precomposedStringWithCanonicalMapping.split(separator: "\n")
        let pairs = lines.flatMap { line in
            let words = line.split(separator: " ").map(String.init)
            return words.dropFirst().map { ($0, words[0]) }
        }
        return Dictionary(pairs) { first, _ in first }
    }()

    /// The usual spelling, then every way it appears in Tamil letters.
    private static let table = """
        account அக்கவுண்ட் அக்கவுன்ட்
        answer ஆன்சர்
        app ஆப்
        audio ஆடியோ
        auto ஆட்டோ
        backup பேக்கப்
        bank பேங்க் பாங்க்
        battery பேட்டரி
        bill பில்
        bonus போனஸ்
        book புக்
        boss பாஸ்
        branch பிரான்ச் பிராஞ்ச்
        budget பட்ஜெட்
        bug பக்
        build பில்ட்
        bus பஸ்
        button பட்டன்
        call கோல் கோள்
        camera கேமரா
        cancel கேன்சல்
        card கார்ட்
        cash கேஷ்
        charger சார்ஜர்
        chat சாட்
        check செக்
        Chennai சென்னை
        chinna சின்ன
        class கிளாஸ்
        client கிளையன்ட் க்ளையன்ட் கிளைன்ட்
        code கோட்
        coffee காபி காஃபி
        college காலேஜ்
        comment கமெண்ட்
        commit கமிட்
        complete கம்ப்ளீட்
        computer கம்ப்யூட்டர்
        confirm கன்ஃபார்ம் கன்பார்ம் கன்ஃபர்ம்
        copy காப்பி
        correct கரெக்ட்
        cost காஸ்ட்
        customer கஸ்டமர்
        data டேட்டா
        database டேட்டாபேஸ்
        date டேட்
        deck டெக்
        delivery டெலிவரி
        demo டெமோ
        deploy டிப்ளாய் டெப்ளாய்
        design டிசைன்
        dinner டின்னர்
        doctor டாக்டர்
        doubt டவுட்
        down டவுன்
        download டவுன்லோட்
        easy ஈஸி ஈசி
        email ஈமெயில் இமெயில்
        English இங்கிலீஷ்
        error எரர்
        exam எக்ஸாம்
        extra எக்ஸ்ட்ரா
        fast ஃபாஸ்ட் பாஸ்ட்
        feedback ஃபீட்பேக் பீட்பேக்
        file ஃபைல் பைல்
        final ஃபைனல் பைனல்
        finish ஃபினிஷ் பினிஷ்
        fix ஃபிக்ஸ் பிக்ஸ்
        flight ஃப்ளைட் ஃபிளைட் பிளைட்
        folder ஃபோல்டர் போல்டர்
        group குரூப்
        hello ஹலோ
        hi ஹாய்
        hospital ஹாஸ்பிடல் ஆஸ்பிட்டல்
        hotel ஹோட்டல் ஓட்டல்
        idea ஐடியா
        important இம்பார்ட்டன்ட்
        install இன்ஸ்டால்
        internet இன்டர்நெட் இண்டர்நெட்
        issue இஷ்யூ இஸ்யூ இஷ்யு
        job ஜாப்
        laptop லேப்டாப்
        late லேட்
        leave லீவ்
        link லிங்க்
        list லிஸ்ட்
        loan லோன்
        log லாக் லோக்
        login லாகின்
        lunch லன்ச் லஞ்ச் லான்ச்
        madam மேடம்
        mail மெயில்
        manager மேனேஜர்
        market மார்க்கெட்
        meeting மீட்டிங்
        merge மெர்ஜ் மர்ஜ்
        message மெசேஜ் மேசேஜ்
        mobile மொபைல்
        movie மூவி
        network நெட்வொர்க்
        normal நார்மல்
        number நம்பர்
        offer ஆஃபர் ஆபர்
        office ஆபீஸ் ஆஃபீஸ் ஆபிஸ்
        ok ஓகே
        order ஆர்டர்
        page பேஜ்
        parcel பார்சல்
        parking பார்க்கிங்
        password பாஸ்வேர்ட்
        payment பேமெண்ட் பேமென்ட்
        pending பெண்டிங் பென்டிங்
        phone ஃபோன் போன்
        photo ஃபோட்டோ போட்டோ
        plan பிளான் ப்ளான்
        please ப்ளீஸ் பிளீஸ்
        print பிரிண்ட்
        problem ப்ராப்ளம் பிராப்ளம்
        project ப்ராஜெக்ட் பிராஜெக்ட் புராஜெக்ட் ப்ரோஜெக்ட்
        pull புல்
        push புஷ்
        quality குவாலிட்டி
        question கொஸ்டின் கொஸ்டியன்
        ready ரெடி
        record ரெக்கார்ட்
        release ரிலீஸ்
        reply ரிப்ளை
        report ரிப்போர்ட்
        request ரிக்வெஸ்ட் ரெக்வெஸ்ட்
        restaurant ரெஸ்டாரன்ட்
        result ரிசல்ட்
        review ரிவ்யூ ரிவியூ ரெவ்யூ
        road ரோட்
        salary சேலரி சாலரி
        schedule ஷெட்யூல் ஸ்கெட்யூல்
        school ஸ்கூல்
        screen ஸ்கிரீன் ஸ்க்ரீன்
        send சென்ட்
        server சர்வர் செர்வர்
        service சர்வீஸ்
        share ஷேர்
        shop ஷாப்
        signal சிக்னல்
        simple சிம்பிள்
        sir சார்
        slide ஸ்லைட்
        slow ஸ்லோ
        solution சொல்யூஷன்
        sorry சாரி
        start ஸ்டார்ட்
        stop ஸ்டாப்
        super சூப்பர்
        support சப்போர்ட்
        system சிஸ்டம்
        Tamil தமிழ்
        task டாஸ்க்
        taxi டாக்ஸி
        tea டீ
        team டீம்
        test டெஸ்ட்
        testing டெஸ்டிங்
        thanks தேங்க்ஸ்
        ticket டிக்கெட்
        time டைம்
        total டோட்டல்
        traffic டிராஃபிக் ட்ராஃபிக் டிராபிக்
        train டிரெயின் ட்ரெயின்
        trip டிரிப் ட்ரிப்
        update அப்டேட்
        upload அப்லோட்
        urgent அர்ஜென்ட் அர்ஜெண்ட்
        version வெர்ஷன்
        video வீடியோ
        website வெப்சைட் வெப்ஸைட்
        week வீக்
        weekend வீக்எண்ட் வீக்கெண்ட்
        wifi வைஃபை வைபை
        work வொர்க் ஒர்க்
        """
}

private extension String {
    func removing(_ ending: String) -> String? {
        let letters = Array(unicodeScalars), endingLetters = Array(ending.unicodeScalars)
        guard letters.count > endingLetters.count, letters.suffix(endingLetters.count).elementsEqual(endingLetters) else {
            return nil
        }
        return String(String.UnicodeScalarView(letters.dropLast(endingLetters.count)))
    }
}
