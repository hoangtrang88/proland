import {
  createContactSubmitHandler,
  facebookMessengerHref,
  renderContactChannels,
} from "./contact-ui.mjs";

const propertyList = document.querySelector("#property-list");
const propertyDetail = document.querySelector("#property-detail");
const pageMessage = document.querySelector("#page-message");
const listingControls = document.querySelector("#listing-controls");
const searchInput = document.querySelector("#property-search");
const typeFilter = document.querySelector("#property-type");
const statusFilter = document.querySelector("#property-status");
const form = document.querySelector("#contact-form");
const formMessage = document.querySelector("#form-message");
const directContactLinks = document.querySelector("#direct-contact-links");
const directContactMessage = document.querySelector("#direct-contact-message");
const pageIntro = document.querySelector(".intro");
let allProperties = [];
let dataWarning = "";

function makeElement(tag, className, text) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

function formatPrice(price) {
  if (price === null || price === undefined) return "Liên lạc để biết giá";
  return new Intl.NumberFormat("vi-VN").format(price) + " đ";
}

function statusLabel(status) {
  if (status === "sold") return "Đã bán";
  if (status === "reserved") return "Đang giữ chỗ";
  return "Còn bán";
}

function makeImage(image) {
  const element = document.createElement("img");
  element.className = "property-image";
  element.src = image.src;
  element.alt = image.alt;
  element.loading = "lazy";
  return element;
}

function renderSellerContacts(property) {
  const contacts = property.seller_contact;
  if (!contacts) return null;

  const channels = [
    ["phone", "Điện thoại", (value) => `tel:${value.replace(/[^\d+]/g, "")}`],
    ["zalo", "Zalo", (value) => `https://zalo.me/${value.replace(/\D/g, "")}`],
    ["viber", "Viber", (value) => `viber://chat?number=${encodeURIComponent(value.trim())}`],
    ["whatsapp", "WhatsApp", (value) => `https://wa.me/${value.replace(/\D/g, "")}`],
    ["facebook_messenger", "Facebook Messenger", facebookMessengerHref],
  ];
  const links = makeElement("div", "seller-contacts");
  links.setAttribute("aria-label", "Liên lạc trực tiếp với người bán");

  for (const [key, label, createHref] of channels) {
    const value = contacts[key];
    if (typeof value !== "string" || !value.trim()) continue;
    const href = createHref(value);
    if (!href) continue;
    const link = makeElement("a", "seller-contact-link", `${label}: ${value}`);
    link.href = href;
    if (link.href.startsWith("https:")) {
      link.target = "_blank";
      link.rel = "noopener noreferrer";
    }
    links.append(link);
  }

  return links.childElementCount > 0 ? links : null;
}

function renderCard(property) {
  const card = makeElement("article", "property-card");
  const link = makeElement("a");
  link.href = `/?id=${encodeURIComponent(property.id)}`;

  if (property.images.length > 0) {
    const cover = property.images.find((image) => image.cover) ?? property.images[0];
    link.append(makeImage(cover));
  } else {
    link.append(makeElement("div", "property-image-placeholder", "Chưa có ảnh"));
  }

  const copy = makeElement("div", "card-copy");
  copy.append(makeElement("h2", "", property.title));
  copy.append(makeElement("p", "card-meta", property.type === "land" ? "Đất" : "Nhà"));
  copy.append(makeElement("p", "status-badge", statusLabel(property.status)));
  copy.append(makeElement("p", "property-location", property.location.public_label));
  copy.append(makeElement("p", "price", formatPrice(property.price_vnd)));
  link.append(copy);
  card.append(link);
  const sellerContacts = renderSellerContacts(property);
  if (sellerContacts) card.append(sellerContacts);
  return card;
}

function renderDetail(property) {
  propertyDetail.replaceChildren();
  const back = makeElement("a", "back-link", "← Quay lại danh sách");
  back.href = "/";
  propertyDetail.append(back);

  const card = makeElement("article", "property-detail-card");
  if (property.images.length > 0) {
    const gallery = makeElement("div", "detail-gallery");
    property.images.forEach((image) => gallery.append(makeImage(image)));
    card.append(gallery);
  }

  const copy = makeElement("div", "detail-copy");
  copy.append(makeElement("p", "eyebrow", property.type === "land" ? "ĐẤT" : "NHÀ"));
  copy.append(makeElement("h1", "", property.title));
  copy.append(makeElement("p", "property-location", property.location.public_label));
  copy.append(makeElement("p", "status-badge", statusLabel(property.status)));

  const facts = [];
  if (property.land_area_m2 !== null && property.land_area_m2 !== undefined) {
    facts.push(`Diện tích đất: ${property.land_area_m2} m²`);
  }
  copy.append(makeElement("p", "card-meta", facts.join(" · ")));
  copy.append(makeElement("p", "price", formatPrice(property.price_vnd)));
  if (
    property.type === "land"
    && property.price_vnd !== null
    && property.land_area_m2 > 0
  ) {
    const unitPrice = Math.round(property.price_vnd / property.land_area_m2);
    copy.append(makeElement("p", "card-meta", `Đơn giá tham khảo: ${formatPrice(unitPrice)}/m²`));
  }
  copy.append(makeElement("p", "", property.description));
  if (property.legal_summary) {
    copy.append(makeElement("p", "card-meta", `Thông tin pháp lý: ${property.legal_summary}`));
  }

  const detailFields = property.type === "land"
    ? [
        ["frontage_m", "Mặt tiền", " m"],
        ["depth_m", "Chiều sâu", " m"],
        ["road_width_m", "Đường vào", " m"],
        ["residential_area_m2", "Diện tích đất ở", " m²"],
        ["orientation", "Hướng", ""],
      ]
    : [
        ["floors", "Số tầng", ""],
        ["bedrooms", "Phòng ngủ", ""],
        ["bathrooms", "Phòng tắm", ""],
        ["construction_area_m2", "Diện tích xây dựng", " m²"],
        ["total_floor_area_m2", "Tổng diện tích sàn", " m²"],
      ];
  const detailValues = property.type === "land" ? property.land_details : property.house_details;
  const specifications = makeElement("dl", "specifications");

  for (const [field, label, unit] of detailFields) {
    const value = detailValues?.[field];
    if (typeof value !== "number" && typeof value !== "string") continue;
    const entry = makeElement("div");
    entry.append(makeElement("dt", "", label));
    entry.append(makeElement("dd", "", `${value}${unit}`));
    specifications.append(entry);
  }

  if (specifications.childElementCount > 0) copy.append(specifications);

  const nearbyPlaces = property.type === "land" ? property.land_details?.nearby_places ?? [] : [];
  if (nearbyPlaces.length > 0) {
    copy.append(makeElement("h2", "", "Tiện ích lân cận"));
    const nearbyList = makeElement("ul");
    nearbyPlaces.forEach((place) => {
      const distance = typeof place.distance_km === "number"
        ? ` · khoảng ${new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 1 }).format(place.distance_km)} km`
        : "";
      nearbyList.append(makeElement("li", "", `${place.name}${distance}`));
    });
    copy.append(nearbyList);
  }

  if (property.highlights.length > 0) {
    const list = makeElement("ul");
    property.highlights.forEach((highlight) => {
      list.append(makeElement("li", "", highlight));
    });
    copy.append(list);
  }

  const sellerContacts = renderSellerContacts(property);
  if (sellerContacts) copy.append(sellerContacts);

  card.append(copy);
  propertyDetail.append(card);
}

async function loadProperties() {
  const response = await fetch("/api/properties");
  if (!response.ok) throw new Error("Không tải được danh sách bất động sản.");
  dataWarning = response.headers.get("x-property-data-warning") === "true"
    ? "Một số tin bị bỏ qua do dữ liệu sai hoặc trùng mã; vui lòng kiểm tra các JSON."
    : "";
  const properties = await response.json();
  if (!Array.isArray(properties)) throw new Error("Danh sách tin không hợp lệ.");
  return properties;
}

function renderListing() {
  const query = searchInput.value.trim().toLocaleLowerCase("vi");
  const type = typeFilter.value;
  const status = statusFilter.value;
  const matchingProperties = allProperties.filter((property) => {
    const searchableText = `${property.title} ${property.location.public_label}`.toLocaleLowerCase("vi");
    return (!query || searchableText.includes(query))
      && (!type || property.type === type)
      && (!status || property.status === status);
  });

  propertyList.replaceChildren();
  matchingProperties.forEach((property) => propertyList.append(renderCard(property)));
  const resultMessage = allProperties.length === 0
    ? "Chưa có tin được công khai. Hãy thêm JSON bằng dữ liệu đã xác minh."
    : matchingProperties.length === 0
      ? "Không tìm thấy tin phù hợp với tiêu chí đã chọn."
      : "";
  pageMessage.textContent = [dataWarning, resultMessage].filter(Boolean).join(" ");
}

async function renderPage() {
  try {
    allProperties = await loadProperties();
    const propertyId = new URLSearchParams(window.location.search).get("id");

    if (propertyId) {
      const propertyResponse = await fetch(`/api/properties/${encodeURIComponent(propertyId)}`);
      if (!propertyResponse.ok) {
        pageMessage.textContent = [
          dataWarning,
          "Không tìm thấy tin này hoặc tin chưa được công khai.",
        ].filter(Boolean).join(" ");
        listingControls.hidden = true;
        return;
      }
      pageMessage.textContent = dataWarning;
      const property = await propertyResponse.json();
      pageIntro.hidden = true;
      renderDetail(property);
      propertyList.hidden = true;
      listingControls.hidden = true;
      return;
    }

    renderListing();
  } catch {
    pageMessage.textContent = "Không tải được nội dung do dữ liệu hoặc kết nối không hợp lệ. Vui lòng kiểm tra JSON và thử tải lại trang.";
  }
}

searchInput.addEventListener("input", renderListing);
typeFilter.addEventListener("change", renderListing);
statusFilter.addEventListener("change", renderListing);

form.addEventListener("submit", createContactSubmitHandler({
  form,
  formMessage,
  getPropertyId: () => new URLSearchParams(window.location.search).get("id"),
  request: (payload) => fetch("/api/contact", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  }),
}));

async function loadContactChannels() {
  try {
    const response = await fetch("/contact-links.json");
    if (!response.ok) throw new Error("Contact channel configuration is unavailable.");
    directContactLinks.replaceChildren(renderContactChannels(await response.json(), document));
  } catch {
    directContactLinks.replaceChildren(renderContactChannels({}, document));
    directContactMessage.textContent = "Không tải được cấu hình các kênh liên lạc trực tiếp.";
  }
}

renderPage();
loadContactChannels();
