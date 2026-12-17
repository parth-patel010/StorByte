export function createLatestRequestGuard() {
  let latestRequestId = 0;

  return {
    next() {
      latestRequestId += 1;
      return latestRequestId;
    },

    isCurrent(requestId: number) {
      return requestId === latestRequestId;
    },

    invalidate() {
      latestRequestId += 1;
    },
  };
}