import React from "react";
import { GALLERY_META, getLuluAsset } from "../assets/luluAssets";

interface GalleryModalProps {
  open: boolean;
  onClose: () => void;
}

export const GalleryModal: React.FC<GalleryModalProps> = ({ open, onClose }) => {
  if (!open) return null;

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      className="fixed inset-0 z-50 bg-black/45 flex items-center justify-center p-4"
    >
      <div className="anim-pop w-full max-w-3xl toy-card rounded-3xl overflow-hidden max-h-[90vh] flex flex-col">
        <div className="px-5 py-4 border-b-2 border-[var(--card-border)] tint-4 flex items-center justify-between">
          <div>
            <h2 className="text-sm font-bold">🎨 水豚噜噜专属 3D 形象图鉴（共 6 款）</h2>
            <p className="text-xs text-[var(--muted-foreground)] mt-0.5">
              已去底封装为轻量 WebP 贴纸素材，随桌面端自动切换展示
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="bouncy-btn px-3 py-1 rounded-xl bg-[var(--card)] text-xs font-bold cursor-pointer"
          >
            关闭
          </button>
        </div>
        <div className="p-5 overflow-y-auto grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-4 text-xs">
          {GALLERY_META.map((item) => (
            <div
              key={item.key}
              className="toy-card toy-card-interactive rounded-3xl p-4 bg-[var(--background)] flex flex-col items-center text-center gap-2.5"
            >
              <div className="w-32 h-32 rounded-2xl bg-[var(--card)] border border-[var(--border)] p-2 flex items-center justify-center">
                <img
                  src={getLuluAsset(item.key)}
                  alt={item.title}
                  className="w-full h-full object-contain lulu-sticker"
                />
              </div>
              <div className="font-bold text-sm">{item.title}</div>
              <div className="text-[var(--muted-foreground)] leading-relaxed">{item.desc}</div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
