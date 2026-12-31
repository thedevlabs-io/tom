import TomCore
import Testing

struct TanglishTests {
    @Test(arguments: [
        ("ஆயிடுச்சு", "aayiduchu"), ("பண்ணிட்டு", "pannittu"), ("நாளைக்கு", "naalaikku"), ("இருக்கு", "irukku"),
        ("பண்ணனும்", "pannanum"), ("மழை", "mazhai"), ("என்று", "endru"), ("நினைக்கிறேன்", "ninaikkiren"),
        ("அப்புறம்", "appuram"), ("பண்றேன்", "panren"), ("சரி", "sari"), ("இந்த", "indha"), ("ரொம்ப", "romba"),
        ("கொஞ்சம்", "konjam"), ("வாங்க", "vaanga"), ("வேண்டாம்", "vendaam"), ("பார்க்க", "paarka"),
        ("எடுத்து", "eduthu"), ("நன்றி", "nandri"), ("வெற்றி", "vetri"), ("என்கிட்ட", "enkitta"),
        ("முடிஞ்சது", "mudinjadhu"), ("அம்மா", "amma"), ("வா", "vaa"), ("ஞாயிறு", "nyaayiru"), ("தெரியாது", "theriyaadhu"),
        ("கஷ்டம்", "kashtam"), ("போய்", "poi"), ("ஏன்", "yen"), ("ஏன்னா", "yenna"), ("ஆனா", "aana"), ("காரா", "kaara"), ("செக்கு", "chekku"), ("போனா", "pona"),
    ])
    func spellsTamilByItsSound(tamil: String, typed: String) {
        #expect(Tanglish.inEnglishLetters(tamil).lowercased() == typed)
    }

    @Test(arguments: [
        ("மீட்டிங்", "meeting"), ("மீட்டிங்க்கு", "meetingku"), ("ஆபீஸுக்கு", "officeku"), ("சர்வர்ல", "serverla"),
        ("லீவு", "leave"), ("கரெக்டா", "correcta"), ("ரெடியா", "readya"), ("ஃபைல்ஸ்", "files"), ("காபி", "coffee"), ("காப்பி", "copy"), ("கொஸ்டின்னு", "questionnu"), ("லேட்டா", "latea"),
        ("பஸ்ஸுக்கு", "busku"), ("டிக்கெட்டு", "ticket"), ("சென்னையில்", "chennaiyil"), ("மீட்டிங்குக்கு", "meetingku"),
    ])
    func spellsEnglishWordsTheEnglishWay(tamil: String, typed: String) {
        #expect(Tanglish.inEnglishLetters(tamil).lowercased() == typed)
    }

    @Test func writesAWholeSentence() {
        let heard = "மீட்டிங்க்கு லேட் ஆயிடுச்சு, traffic. நாளைக்கு client call இருக்கா?"
        #expect(Tanglish.inEnglishLetters(heard) == "Meetingku late aayiduchu, traffic. Naalaikku client call irukka?")
    }

    @Test func dropsTheLinkingConsonantBetweenWords() {
        #expect(Tanglish.inEnglishLetters("நாளைக்குக் காலையில் மழை வரும்.") == "Naalaikku kaalaiyil mazhai varum.")
        #expect(Tanglish.inEnglishLetters("ஸ்கிப் பண்ணு, ஹெல்ப் பண்ணு") == "Skip pannu, help pannu")
    }

    @Test func leavesEnglishAlone() {
        #expect(Tanglish.inEnglishLetters("Open thedevlabs.io and version 2.0. thanks") == "Open thedevlabs.io and version 2.0. Thanks")
        #expect(Tanglish.inEnglishLetters("") == "")
    }
}
