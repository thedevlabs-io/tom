import SwiftUI

/// A page whose header stays in place while the rest scrolls.
struct Page<Header: View, Content: View>: View {
    @ViewBuilder let header: Header
    @ViewBuilder let content: Content
    @StateObject private var position = Local(ScrollPosition())
    @StateObject private var ends = Local(ScrollEnds())

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) { header }
                .frame(height: 36)
                .inColumn()
                .padding(.top, 30)
                .padding(.bottom, 14)
            Rectangle().fill(Theme.border).frame(height: 1).opacity(ends.value.isAtTop ? 0 : 1)
            ScrollView {
                VStack(alignment: .leading, spacing: 0) { content }
                    .inColumn()
                    .padding(.top, 10)
                    .padding(.bottom, 32)
            }
            .scrollIndicators(.never)
            .scrollPosition($position.value)
            .onScrollGeometryChange(for: ScrollEnds.self, of: ScrollEnds.init) { ends.value = $1 }
            .overlay(alignment: .bottomTrailing) { jumps }
        }
    }

    private var jumps: some View {
        VStack(spacing: 6) {
            if ends.value.isFarFromTop { jump("Scroll to the top", "arrow.up", .top) }
            if ends.value.isFarFromBottom { jump("Scroll to the bottom", "arrow.down", .bottom) }
        }
        // Inside the margin, so that they never cover the text.
        .padding(.trailing, 3)
        .padding(.bottom, 16)
        .animation(.easeOut(duration: 0.15), value: ends.value)
    }

    private func jump(_ name: String, _ icon: String, _ edge: Edge) -> some View {
        IconButton(name: name, icon: icon, color: Theme.text) {
            withAnimation(.snappy) { position.value.scrollTo(edge: edge) }
        }
        .background(Theme.card, in: .rect(cornerRadius: Corner.control))
        .overlay { RoundedRectangle(cornerRadius: Corner.control).strokeBorder(Theme.border) }
        .shadow(color: .black.opacity(0.18), radius: 5, y: 2)
    }
}

/// How far a page is from both of its ends. It only changes at these limits, not with every movement.
private struct ScrollEnds: Equatable {
    private static let far = 300.0

    var isAtTop = true
    var isFarFromTop = false
    var isFarFromBottom = false

    init() {}

    init(_ geometry: ScrollGeometry) {
        let above = geometry.contentOffset.y + geometry.contentInsets.top
        isAtTop = above <= 0
        isFarFromTop = above > Self.far
        isFarFromBottom = geometry.contentSize.height - geometry.visibleRect.maxY > Self.far
    }
}

struct PageTitle: View {
    let text: String
    var color = Theme.text

    var body: some View {
        Text(text).font(Theme.title).kerning(-0.6).foregroundStyle(color).fixedSize()
    }
}

private extension View {
    func inColumn() -> some View {
        frame(maxWidth: 760, alignment: .leading).frame(maxWidth: .infinity).padding(.horizontal, 36)
    }
}
