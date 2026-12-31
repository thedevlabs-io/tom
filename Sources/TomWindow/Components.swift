import SwiftUI
import TomCore

/// A drawing that comes with the app. Its orange can become the colour that the user chose.
struct Drawing: View {
    let name: String
    let size: Double
    var color = AccentColor.orange

    var body: some View {
        if let image { Image(nsImage: image).resizable().frame(width: size, height: size).accessibilityHidden(true) }
    }

    private var image: NSImage? {
        guard let file = Bundle.main.url(forResource: name, withExtension: "svg"),
              let drawing = try? String(contentsOf: file, encoding: .utf8) else { return nil }
        return NSImage(data: Data(drawing.replacing(AccentColor.orange.color.hex, with: color.color.hex).utf8))
    }
}

/// Says who made Tom, and leads to their website.
struct BuiltBy: View {
    var body: some View {
        Link(destination: URL(string: "https://www.thedevlabs.io")!) {
            HStack(spacing: 10) {
                Drawing(name: "thedevlabs", size: 30)
                VStack(alignment: .leading, spacing: 1) {
                    Text("Built by").font(Theme.sans(11.5)).foregroundStyle(Theme.muted)
                    Text("The Dev Labs").font(Theme.sans(13, .medium)).foregroundStyle(Theme.text)
                }
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .pointerStyle(.link)
        .help("www.thedevlabs.io")
        .accessibilityElement(children: .combine)
    }
}

struct PageHeader<Controls: View>: View {
    let title: String
    @ViewBuilder let controls: Controls

    var body: some View {
        HStack(spacing: 10) {
            Text(title).font(Theme.sans(26, .semibold)).kerning(-0.8).foregroundStyle(Theme.text).fixedSize()
            Spacer(minLength: 16)
            controls
        }
        .frame(height: 36)
        .padding(.bottom, 22)
    }
}

/// A page with its own scrolling, aligned with the window's top edge.
struct Page<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) { content }
                .frame(maxWidth: 760, alignment: .leading)
                .frame(maxWidth: .infinity)
                .padding(.horizontal, 36)
                .padding(.top, 40)
                .padding(.bottom, 32)
        }
        .scrollIndicators(.never)
    }
}

extension View {
    func card(padding: Double = 16) -> some View {
        self.padding(padding)
            .background(Theme.card, in: .rect(cornerRadius: Corner.card))
            .overlay { RoundedRectangle(cornerRadius: Corner.card).strokeBorder(Theme.border) }
    }
}

struct SectionTitle: View {
    let text: String

    var body: some View {
        Text(text).font(Theme.sans(13, .medium)).foregroundStyle(Theme.muted).padding(.top, 26).padding(.bottom, 10)
    }
}

struct Tag: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Theme.mono(11))
            .foregroundStyle(Theme.muted)
            .padding(.horizontal, 7)
            .padding(.vertical, 2)
            .background(Theme.raised, in: .rect(cornerRadius: Corner.mark))
    }
}

/// A key as it looks on a keyboard.
struct Keycap: View {
    let name: String
    var isActive = false
    @Environment(\.accent) private var accent

    var body: some View {
        Text(name)
            .font(Theme.sans(13, .medium))
            .foregroundStyle(isActive ? accent.text : Theme.text)
            .padding(.horizontal, 11)
            .frame(minWidth: 34, minHeight: 30)
            .background {
                RoundedRectangle(cornerRadius: Corner.control)
                    .fill(isActive ? accent.soft : Theme.raised)
                    .shadow(color: .black.opacity(0.2), radius: 0, y: isActive ? 0 : 1.5)
            }
            .overlay { RoundedRectangle(cornerRadius: Corner.control).strokeBorder(isActive ? accent.fill : Theme.border) }
    }
}

struct FilledButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.sans(13, .semibold))
            .foregroundStyle(Theme.background)
            .fixedSize()
            .padding(.horizontal, 16)
            .frame(height: 34)
            .background(Theme.text, in: .rect(cornerRadius: Corner.control))
            .opacity(configuration.isPressed ? 0.8 : 1)
            .contentShape(.rect)
    }
}

struct QuietButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.sans(13, .medium))
            .foregroundStyle(Theme.text)
            .fixedSize()
            .padding(.horizontal, 14)
            .frame(height: 32)
            .background(configuration.isPressed ? Theme.raised : .clear, in: .rect(cornerRadius: Corner.control))
            .overlay { RoundedRectangle(cornerRadius: Corner.control).strokeBorder(Theme.border) }
            .contentShape(.rect)
    }
}

struct IconButton: View {
    let name: String
    let icon: String
    var color = Theme.muted
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: icon)
                .font(.system(size: 13, weight: .medium))
                .foregroundStyle(color)
                .frame(width: 30, height: 30)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(name)
        .accessibilityLabel(name)
    }
}

/// One of a few choices, all visible.
struct Choice<Value: Hashable>: View {
    @Binding var selection: Value
    let options: [(value: Value, name: String)]

    var body: some View {
        HStack(spacing: 2) {
            ForEach(options, id: \.value) { option in
                Button { selection = option.value } label: {
                    Text(option.name)
                        .font(Theme.sans(13, .medium))
                        .foregroundStyle(option.value == selection ? Theme.text : Theme.muted)
                        .padding(.horizontal, 13)
                        .frame(height: 28)
                        .background(option.value == selection ? Theme.raised : .clear, in: .rect(cornerRadius: Corner.mark))
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(option.value == selection ? .isSelected : [])
            }
        }
        .padding(3)
        .background(Theme.card, in: .rect(cornerRadius: Corner.control))
        .overlay { RoundedRectangle(cornerRadius: Corner.control).strokeBorder(Theme.border) }
    }
}

/// One of many choices, in a menu.
struct Dropdown<Value: Hashable>: View {
    @Binding var selection: Value
    let options: [(value: Value, name: String)]

    var body: some View {
        Menu {
            Picker("", selection: $selection) { ForEach(options, id: \.value) { Text($0.name) } }.pickerStyle(.inline).labelsHidden()
        } label: {
            HStack(spacing: 8) {
                Text(options.first { $0.value == selection }?.name ?? "").font(Theme.sans(13, .medium)).lineLimit(1).truncationMode(.middle)
                    .frame(maxWidth: 240)
                Image(systemName: "chevron.down").font(.system(size: 9, weight: .bold)).foregroundStyle(Theme.muted)
            }
            .foregroundStyle(Theme.text)
            .padding(.horizontal, 14)
            .frame(height: 32)
            .overlay { RoundedRectangle(cornerRadius: Corner.control).strokeBorder(Theme.border) }
            .contentShape(.rect)
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .fixedSize()
    }
}

struct SearchField: View {
    let prompt: String
    @Binding var text: String

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").font(.system(size: 12, weight: .medium)).foregroundStyle(Theme.muted)
            TextField("", text: $text, prompt: Text(prompt).foregroundStyle(Theme.muted))
                .textFieldStyle(.plain)
                .font(Theme.sans(13))
                .foregroundStyle(Theme.text)
        }
        .padding(.horizontal, 13)
        .frame(maxWidth: 220)
        .frame(height: 34)
        .background(Theme.card, in: .rect(cornerRadius: Corner.control))
        .overlay { RoundedRectangle(cornerRadius: Corner.control).strokeBorder(Theme.border) }
    }
}

struct ProblemLabel: View {
    let text: String

    var body: some View {
        Label(text, systemImage: "exclamationmark.circle").font(Theme.sans(12.5)).foregroundStyle(Theme.danger)
    }
}

/// A row in a settings card: a title, an explanation, and something to change it with.
struct SettingRow<Control: View>: View {
    let title: String
    var detail: String?
    var problem: String?
    @ViewBuilder let control: Control

    var body: some View {
        HStack(alignment: .center, spacing: 20) {
            VStack(alignment: .leading, spacing: 3) {
                Text(title).font(Theme.sans(14, .medium)).foregroundStyle(Theme.text)
                if let detail { Text(detail).font(Theme.sans(12.5)).foregroundStyle(Theme.muted).lineSpacing(2) }
                if let problem { ProblemLabel(text: problem) }
            }
            Spacer(minLength: 0)
            control
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 14)
    }
}

struct SettingGroup<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(spacing: 0) {
            Group(subviews: content) { rows in
                ForEach(rows) { row in
                    if row.id != rows.first?.id { Rectangle().fill(Theme.border).frame(height: 1) }
                    row
                }
            }
        }
        .card(padding: 0)
    }
}

/// What a page shows before there is anything on it.
struct EmptyNote<Extra: View>: View {
    let icon: String
    let title: String
    let text: String
    @ViewBuilder let extra: Extra

    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: icon).font(.system(size: 26, weight: .medium)).foregroundStyle(Theme.muted)
            Text(title).font(Theme.sans(17, .semibold)).foregroundStyle(Theme.text)
            Text(text).font(Theme.sans(13.5)).foregroundStyle(Theme.muted).multilineTextAlignment(.center).lineSpacing(3)
                .frame(maxWidth: 380)
            extra
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 72)
    }
}
