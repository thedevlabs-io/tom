import SwiftUI
import TomCore

/// The colours to choose from.
struct ColorChoice: View {
    @Binding var selection: AccentColor

    var body: some View {
        HStack(spacing: 6) {
            ForEach(AccentColor.allCases, id: \.self) { option in
                Button { selection = option } label: {
                    RoundedRectangle(cornerRadius: Corner.mark)
                        .fill(Color(nsColor: NSColor(option.color)))
                        .frame(width: 18, height: 18)
                        .padding(4)
                        .overlay { RoundedRectangle(cornerRadius: Corner.control).strokeBorder(option == selection ? Theme.text : .clear, lineWidth: 1.5) }
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .help(option.name)
                .accessibilityLabel(option.name)
                .accessibilityAddTraits(option == selection ? .isSelected : [])
            }
        }
    }
}

/// A small picture of the screen. Clicking a spot puts the recording badge there.
struct PositionPicker: View {
    @Binding var selection: BadgePosition
    @Environment(\.accent) private var accent

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) { ForEach(BadgePosition.allCases.filter(\.isAtTop), id: \.self, content: spot) }
            HStack(spacing: 0) { ForEach(BadgePosition.allCases.filter { !$0.isAtTop }, id: \.self, content: spot) }
        }
        .padding(3)
        .frame(width: 156, height: 96)
        .background(Theme.background, in: .rect(cornerRadius: Corner.control))
        .overlay { RoundedRectangle(cornerRadius: Corner.control).strokeBorder(Theme.border) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Place of the recording badge")
    }

    private func spot(_ position: BadgePosition) -> some View {
        let isSelected = position == selection
        return Button { selection = position } label: {
            RoundedRectangle(cornerRadius: 3)
                .fill(isSelected ? accent.fill : Theme.border)
                .frame(width: isSelected ? 32 : 24, height: 10)
                .padding(8)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: position.isAtTop ? .top : .bottom)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(position.name)
        .accessibilityLabel(position.name)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .animation(.snappy(duration: 0.2), value: selection)
    }
}
