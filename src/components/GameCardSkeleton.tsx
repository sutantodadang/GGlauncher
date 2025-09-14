import React from "react";

export const GameCardSkeleton: React.FC = () => {
  return (
    <div className="bg-gray-800 rounded-lg overflow-hidden shadow-lg animate-pulse">
      {/* Image Skeleton */}
      <div className="aspect-video bg-gray-700"></div>

      {/* Content Skeleton */}
      <div className="p-4">
        {/* Title Skeleton */}
        <div className="h-6 bg-gray-700 rounded mb-2"></div>

        {/* Developer/Publisher Skeleton */}
        <div className="mb-3">
          <div className="h-4 bg-gray-700 rounded w-3/4 mb-1"></div>
          <div className="h-3 bg-gray-700 rounded w-1/2"></div>
        </div>

        {/* Button Skeleton */}
        <div className="h-10 bg-gray-700 rounded"></div>
      </div>
    </div>
  );
};

export const GameLibrarySkeleton: React.FC = () => {
  return (
    <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6">
      {Array.from({ length: 8 }).map((_, index) => (
        <GameCardSkeleton key={index} />
      ))}
    </div>
  );
};
