import heroChill from "./lulu_hero_chill.webp";
import heroGift from "./lulu_hero_gift.webp";
import heroIce from "./lulu_hero_ice.webp";
import avatarWorker from "./lulu_avatar_worker.webp";
import avatarScholar from "./lulu_avatar_scholar.webp";
import avatarSpace from "./lulu_avatar_space.webp";

export const LULU_ASSETS: Record<string, string> = {
  heroChill,
  heroGift,
  heroIce,
  avatarWorker,
  avatarScholar,
  avatarSpace,
};

export function getLuluAsset(key: string): string {
  return LULU_ASSETS[key] ?? heroChill;
}

export const GALLERY_META = [
  { key: "heroChill", title: "佛系泡澡 · 顶橘常态", desc: "主面板日常状态 / 个人 Pro 头像" },
  { key: "heroGift", title: "抱橘领奖 · 待签到态", desc: "存在可领每日签到积分时触发" },
  { key: "heroIce", title: "冷静顶冰 · 临期预警态", desc: "积分接近耗尽或临期包即将失效时触发" },
  { key: "avatarWorker", title: "领带打工噜 · 企业版", desc: "团队/企业计费账号专用头像" },
  { key: "avatarScholar", title: "学霸眼镜噜 · 教育公益", desc: "公益教育计划账号专用头像" },
  { key: "avatarSpace", title: "太空泡噜 · WorkBuddy AI", desc: "国际版 AI 站点账号专用头像" },
];
